//! On-disk replica (architecture 6.3): `events.log` is append-only, each record a u32-LE length
//! then the event bytes. `open` replays it through the replica (so every event is verified again)
//! and truncates a torn tail. Side files (`moderation.json`) are written temp-then-rename.
//! Adapted from Pukaar `persist.rs` (`write_atomic`, the truncated-tail rule); Pukaar rewrote the
//! whole log per save, this appends.

use crate::event::MAX_EVENT_BYTES;
use crate::reducer::Local;
use crate::replica::Replica;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

const LOG: &str = "events.log";
const LOCAL: &str = "moderation.json";

/// Write `data` to `path` so a crash leaves the old file or the new one, never half.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
    }
    fs::rename(tmp, path)
}

pub struct Log {
    file: File,
}

/// Replay `dir/events.log` into `into`, cut off a torn tail, and return the log ready to append.
/// Records that fail the replica (bad signature, weak pow) are skipped, not fatal.
/// Parked events are logged too, so they come back after a restart.
pub fn open(dir: &Path, now_ms: u64, into: &mut Replica) -> io::Result<Log> {
    fs::create_dir_all(dir)?;
    let path = dir.join(LOG);
    let buf = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e),
    };
    let mut good = 0;
    while let Some(head) = buf.get(good..good + 4) {
        let n = u32::from_le_bytes(head.try_into().expect("4 bytes")) as usize;
        let Some(rec) = buf.get(good + 4..).and_then(|r| r.get(..n)).filter(|_| n <= MAX_EVENT_BYTES) else {
            break;
        };
        let _ = into.insert_bytes(rec, now_ms);
        good += 4 + n;
    }
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    if good < buf.len() {
        file.set_len(good as u64)?;
        file.sync_all()?;
    }
    Ok(Log { file })
}

impl Log {
    /// One `write` per record. Call after `Replica::insert_bytes` answers Added or Parked.
    /// ponytail: after an Err the tail may be torn, so reopen the log (it truncates) before more writes.
    pub fn append(&mut self, event_bytes: &[u8]) -> io::Result<()> {
        let mut rec = Vec::with_capacity(4 + event_bytes.len());
        rec.extend((event_bytes.len() as u32).to_le_bytes());
        rec.extend(event_bytes);
        self.file.write_all(&rec)
    }

    /// fsync: right after our own event, and every couple of seconds for received ones.
    pub fn sync(&self) -> io::Result<()> {
        self.file.sync_data()
    }
}

/// Rewrite `events.log` from what the replica holds (held and parked) and reopen it for appends.
/// For a removed event: the log is append-only, so it would come back after a restart.
pub fn rewrite(dir: &Path, r: &Replica) -> io::Result<Log> {
    let path = dir.join(LOG);
    let buf: Vec<u8> = r.iter().chain(r.parked()).flat_map(|e| [&(e.bytes.len() as u32).to_le_bytes()[..], &e.bytes].concat()).collect();
    write_atomic(&path, &buf)?;
    Ok(Log { file: OpenOptions::new().append(true).open(path)? })
}

pub fn save_local(dir: &Path, local: &Local) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    write_atomic(&dir.join(LOCAL), &serde_json::to_vec(local).map_err(io::Error::other)?)
}

/// A missing or unreadable file gives the empty list.
#[must_use]
pub fn load_local(dir: &Path) -> Local {
    fs::read(dir.join(LOCAL)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{new_key, sign, Body, Event, Unsigned, Who, ZERO};
    use crate::reducer::view;
    use crate::replica::{no_pow, Outcome};
    use std::path::PathBuf;

    const NOW: u64 = 1 << 20;

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Dir {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let d = std::env::temp_dir().join(format!("cairn-{name}-{}-{t}", std::process::id()));
            Dir(d)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn replica() -> Replica {
        Replica::with_pow(no_pow)
    }

    /// A board, a thread, a reply, an edit.
    fn events() -> Vec<Event> {
        let k = new_key();
        let b = sign(&k, Unsigned::new(ZERO, 1 << 16, Body::BoardCreate { name: "b".into(), description: String::new(), min_pow: 0, mods: vec![] }));
        let t = sign(&k, Unsigned::new(b.id, 2 << 16, Body::Thread { title: "t".into(), text: "hello".into(), who: Who::Uid }));
        let r = sign(&k, Unsigned::new(b.id, 3 << 16, Body::Reply { thread: t.id, parent: None, text: "re".into(), who: Who::Anonymous }));
        let e = sign(&k, Unsigned::new(b.id, 4 << 16, Body::Edit { target: t.id, text: "hello v2".into() }));
        vec![b, t, r, e]
    }

    fn write_all(dir: &Path, evs: &[Event]) -> Replica {
        let mut r = replica();
        let mut log = open(dir, NOW, &mut r).unwrap();
        for e in evs {
            if matches!(r.insert_bytes(&e.bytes, NOW), Ok(Outcome::Added | Outcome::Parked)) {
                log.append(&e.bytes).unwrap();
            }
        }
        log.sync().unwrap();
        r
    }

    #[test]
    fn reload_roundtrip_gives_the_same_view() {
        let d = Dir::new("roundtrip");
        let evs = events();
        let before = write_all(&d.0, &evs);
        let mut after = replica();
        open(&d.0, NOW, &mut after).unwrap();
        assert_eq!(after.len(), 4);
        assert_eq!(view(&after, &Local::default()), view(&before, &Local::default()));
        assert_eq!(view(&after, &Local::default()).boards[0].threads[0].post.text, "hello v2");
    }

    #[test]
    fn parked_events_and_duplicates_survive_a_reload() {
        let d = Dir::new("parked");
        let evs = events();
        // the thread arrives before its board; the board record is appended twice
        let mut r = replica();
        let mut log = open(&d.0, NOW, &mut r).unwrap();
        log.append(&evs[1].bytes).unwrap();
        log.append(&evs[0].bytes).unwrap();
        log.append(&evs[0].bytes).unwrap();
        let mut after = replica();
        open(&d.0, NOW, &mut after).unwrap();
        assert_eq!((after.len(), after.pending_len()), (2, 0));
    }

    #[test]
    fn a_torn_tail_is_cut_at_every_possible_length_and_appends_continue() {
        let evs = events();
        let last = evs[3].bytes.len() + 4;
        for cut in 1..=last {
            let d = Dir::new("torn");
            write_all(&d.0, &evs);
            let path = d.0.join(LOG);
            let full = fs::metadata(&path).unwrap().len();
            OpenOptions::new().write(true).open(&path).unwrap().set_len(full - cut as u64).unwrap();
            let mut r = replica();
            let mut log = open(&d.0, NOW, &mut r).unwrap();
            assert_eq!(r.len(), 3, "cut {cut}: the whole records stay");
            assert_eq!(fs::metadata(&path).unwrap().len(), full - last as u64, "cut {cut}: torn bytes are gone");
            log.append(&evs[3].bytes).unwrap();
            let mut again = replica();
            open(&d.0, NOW, &mut again).unwrap();
            assert_eq!(again.len(), 4, "cut {cut}: the log took the append");
        }
    }

    #[test]
    fn garbage_length_and_a_corrupt_record_do_not_lose_what_is_whole() {
        let d = Dir::new("garbage");
        let evs = events();
        write_all(&d.0, &evs[..3]);
        let path = d.0.join(LOG);
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(&u32::MAX.to_le_bytes()).unwrap(); // absurd length
        f.write_all(b"junk").unwrap();
        let mut r = replica();
        open(&d.0, NOW, &mut r).unwrap();
        assert_eq!(r.len(), 3);
        // a framed record with a flipped byte is skipped by the replica, the rest still load
        let mut bad = evs[3].bytes.clone();
        bad[100] ^= 1;
        let mut log = open(&d.0, NOW, &mut replica()).unwrap();
        log.append(&bad).unwrap();
        log.append(&evs[3].bytes).unwrap();
        let mut r = replica();
        open(&d.0, NOW, &mut r).unwrap();
        assert_eq!(r.len(), 4);
    }

    #[test]
    fn a_removed_event_stays_gone_after_a_rewrite_and_reload() {
        let d = Dir::new("rewrite");
        let evs = events();
        let mut r = write_all(&d.0, &evs[..3]);
        assert!(r.remove(&evs[2].id) && !r.remove(&evs[2].id));
        let mut log = rewrite(&d.0, &r).unwrap();
        log.append(&evs[3].bytes).unwrap(); // the reopened log takes appends
        let mut after = replica();
        open(&d.0, NOW, &mut after).unwrap();
        assert_eq!(after.len(), 3);
        assert!(after.get(&evs[2].id).is_none() && after.get(&evs[3].id).is_some());
    }

    #[test]
    fn local_list_roundtrips_and_atomic_write_leaves_no_temp() {
        let d = Dir::new("local");
        assert_eq!(load_local(&d.0), Local::default());
        let mut l = Local::default();
        l.muted.insert([7; 32]);
        l.muted.insert([1; 32]);
        save_local(&d.0, &l).unwrap();
        assert_eq!(load_local(&d.0), l);
        assert!(!d.0.join("moderation.tmp").exists());
        fs::write(d.0.join(LOCAL), b"{not json").unwrap();
        assert_eq!(load_local(&d.0), Local::default(), "a broken file gives the empty list");
    }
}

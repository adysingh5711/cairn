//! Golden vectors for the wire and storage formats. Every value below was produced by the code at
//! the crate versions before the dependency upgrade (postcard 1.1.3, sha2 0.10.9, hkdf 0.12.4,
//! ed25519-dalek 2.2.0, argon2 0.5.3, chacha20poly1305 0.10.1, base64 0.22.1, serde_json 1.0.154).
//! A dependency bump that fails here changed a format: revert the bump, do not edit the vector.
use cairn_logic::backup;
use cairn_logic::event::{decode, sha256, sign, Body, Id, SigningKey, Unsigned, Who, ZERO};
use cairn_logic::keys::{alias_key, key_for, link_body, verify_link, Account, Policy};
use cairn_logic::outbox::{Entry, State};
use cairn_logic::snapshot;
use cairn_logic::wire::Wire;

const PW: &str = "correct horse";
const MS: u64 = 1_700_000_000_000;

fn h(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn hlc(c: u64) -> u64 {
    (MS << 16) | c
}

fn mk(k: &SigningKey, board: Id, c: u64, nonce: u64, body: Body) -> cairn_logic::event::Event {
    let mut u = Unsigned::new(board, hlc(c), body);
    u.pow_nonce = nonce;
    sign(k, u)
}

fn events() -> Vec<cairn_logic::event::Event> {
    let k = SigningKey::from_bytes(&[7; 32]);
    let k2 = SigningKey::from_bytes(&[8; 32]);
    let bc = mk(&k, ZERO, 0, 5, Body::BoardCreate { name: "Garden \u{e9}".into(), description: "d".into(), min_pow: 4, mods: vec![[1; 32], [2; 32]] });
    let b = bc.id;
    vec![
        bc,
        mk(&k, b, 1, 6, Body::Thread { title: "T".into(), text: "hello".into(), who: Who::Uid }),
        mk(&k, b, 2, 7, Body::Reply { thread: [3; 32], parent: Some([4; 32]), text: "re".into(), who: Who::Alias { name: "al".into(), show_uid: true } }),
        mk(&k, b, 3, 8, Body::Reply { thread: [3; 32], parent: None, text: "an".into(), who: Who::Anonymous }),
        mk(&k, b, 4, 9, Body::Edit { target: [5; 32], text: "ed".into() }),
        mk(&k, b, 5, 10, Body::Retract { target: [6; 32] }),
        mk(&k, b, 6, 11, Body::ModHide { target: [6; 32], reason: "spam".into() }),
        sign(&k2, Unsigned::new(b, hlc(7), link_body(&k, &k2))),
    ]
}

/// (id, bytes) of the events above: sig(64) || pubkey(32) || DOMAIN || postcard(Unsigned).
const EVENTS: [(&str, &str); 8] = [
    ("fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac",
     "3557d0eb5278d44a824f28af40f64c54524541b229ba79c1acaa59be015432970265b9fee26d4921049043beffe897f57511e47fba6c2ea04282b72137b1ee09ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c6c6f676f733a636169726e3a6576656e743a3100010000000000000000000000000000000000000000000000000000000000000000808080c0d6fcf3c50105000947617264656e20c3a90164040201010101010101010101010101010101010101010101010101010101010101010202020202020202020202020202020202020202020202020202020202020202"),
    ("b224ceec6ff7e536eac99415d5c47bb79ae92019995acf19f3806331a15d689f",
     "5a518d8c23bb5ee88964946e2c10c2f71c1f71c5fa6205b3a89e106e9a7a4ede79e523e88dbc7ee66d3f4f23cec610b81d7268628e0656df99b5d8c26d911908ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c6c6f676f733a636169726e3a6576656e743a310001fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac818080c0d6fcf3c501060101540568656c6c6f00"),
    ("c45be159c4d7e29c97985b4ddd608c7b41a62cbe01623fa717ae5f5664f7f3a2",
     "46e9df87567c814186dc09553acfdafe8f315dfe7ff0c7a0d3f6ce88b0e6a07b4be948750415bbf228a815eb0af3238852274b5731775c7368d8870c2b98b30bea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c6c6f676f733a636169726e3a6576656e743a310001fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac828080c0d6fcf3c501070203030303030303030303030303030303030303030303030303030303030303030104040404040404040404040404040404040404040404040404040404040404040272650102616c01"),
    ("1fb1c8e9dd056b2541ea92d6ab22e68c7eede67f9ab3b99535c58863764f4775",
     "1d0cfcb02eb6fcf01f657aa390ae1dbd25315cf3a2a37e7e9bfa6234e8e52a0d1dd7e3c05fb78609c4243b58a9876d350ece4965732e71001da7a1a23ece2806ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c6c6f676f733a636169726e3a6576656e743a310001fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac838080c0d6fcf3c501080203030303030303030303030303030303030303030303030303030303030303030002616e02"),
    ("d14a36319610682bede012e3118ac4457de04f2362f57f7925cde32fa9b56fa3",
     "d35e582fbbb4d0d354ee9a1e176d141283e1135ae13780471ae628127201aa4a4f11be276575abe6e1aece8a080552f364c3c6b2210afb9318caac9fa845dc0eea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c6c6f676f733a636169726e3a6576656e743a310001fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac848080c0d6fcf3c50109030505050505050505050505050505050505050505050505050505050505050505026564"),
    ("0f9f16cf3876d4314f3c370d572126323952db3c7962b608c52f97f0e3a270a5",
     "a202f647c3cf6f56128785ebe97ad257ed3324c03a6f6b56b0559c869a945a0e24897db4946e88fa311b1bb466d3b567e602d48f5f914468c36d10f26a237e07ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c6c6f676f733a636169726e3a6576656e743a310001fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac858080c0d6fcf3c5010a040606060606060606060606060606060606060606060606060606060606060606"),
    ("162f534afb9629a79062d96e974d09cc3bc4fc121dc682e7061e21589658f7c2",
     "735fae7a9d74df1cb38f781ad46f6f1e39f5075117cb3b266f528aa886baefdf57140f2554a8a2e21f5c6a7556ec4ce015e43f435c32b1478022e848290d0609ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c6c6f676f733a636169726e3a6576656e743a310001fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac868080c0d6fcf3c5010b050606060606060606060606060606060606060606060606060606060606060606047370616d"),
    ("76525a750a3e83e5aaa945fda512eba79223cc4ed005aa905e18310bbf0cc93b",
     "fc9f7d6b8be0b74c459f7817605fd757682afce059c489e5e8b20886f62d096cfa4755ee08a64bb88f1e3e9a6f44e94ef00d26982f5750d045bbcca5d24da5081398f62c6d1a457c51ba6a4b5f3dbd2f69fca93216218dc8997e416bd17d93ca6c6f676f733a636169726e3a6576656e743a310001fc84d073f5160a3b640eeb4a2a451f6ee4b32e95ba65465cf5efb9d3bbfcc9ac878080c0d6fcf3c5010006ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c402c4c4775ad023eadbdf52339d4a1db0e6ec2c765dab0a27f45203ad5120575118b7111fd4555a054f6789f91ee54e67bd5dbaf902140408c8e49ad59a037eb0b"),
]; 

#[test]
fn event_bytes_ids_and_signatures_are_pinned() {
    let evs = events();
    for (e, (id, bytes)) in evs.iter().zip(EVENTS) {
        assert_eq!(h(&e.id), id);
        assert_eq!(h(&e.bytes), bytes);
        // and the pinned bytes still verify and decode to the same event
        let d = decode(&unhex(bytes)).expect("pinned event decodes");
        assert_eq!((h(&d.id), &d.u), (id.to_string(), &e.u));
        assert_eq!(d.id, sha256(&d.bytes[96..]));
    }
    assert!(verify_link(&evs[7]));
}

#[test]
fn snapshot_bundle_and_manifest_are_pinned() {
    let evs = events();
    let s = snapshot::build(evs.iter(), evs[0].id, (MS / 86_400_000) as u32).unwrap();
    assert_eq!((s.count, s.bytes.len()), (8, 1731));
    assert_eq!(h(&s.sha256), "0ef4099952b4b1e201dab635259ebb8eb99aea7ce81be4849527e3de25716efb");
    let man = snapshot::manifest(&s.bytes, &["zA".to_string()]).unwrap();
    assert_eq!(h(&man), "010ef4099952b4b1e201dab635259ebb8eb99aea7ce81be4849527e3de25716efbc30d01027a410ef4099952b4b1e201dab635259ebb8eb99aea7ce81be4849527e3de25716efbc30d");
}

#[test]
fn wire_encodings_are_pinned() {
    let evs = events();
    let w = [
        Wire::Event(evs[1].bytes.clone()),
        Wire::Digest { bucket: 3, days: vec![(19_675, 2, [1, 2, 3, 4, 5, 6, 7, 8])] },
        Wire::Have { bucket: 1, day: 19_675, ids: vec![[9; 8], [10; 8]] },
        Wire::SnapshotRef(
            snapshot::build(evs.iter(), evs[0].id, (MS / 86_400_000) as u32).unwrap().reference(evs[0].id, 19_675, "zCid".into()),
        ),
    ];
    let want = [
        "1b7d1bbdf53213f5a27be63932e256f8957c42dc5a6b516caad085d3b96e1073",
        "f5d4909de53cf05fc74eba659d0512e8e3abba4a0b0bf75ba20d1e09992e26ac",
        "34b3f589bc6006f83af6af2fedaefb9380f8252253332a33b596710d642da31b",
        "9cb61d684173d564c7682b20fdc81e6e7d48c4c837e58dd94a74d509b3623e88",
    ];
    for (w, want) in w.iter().zip(want) {
        assert_eq!(h(&sha256(&w.encode().unwrap())), want);
        assert_eq!(&Wire::decode(&w.encode().unwrap()).unwrap(), w);
    }
    // the Digest and Have encodings are short enough to pin whole
    assert_eq!(h(&w[1].encode().unwrap()), "010301db9901020102030405060708");
    assert_eq!(h(&w[2].encode().unwrap()), "0201db99010209090909090909090a0a0a0a0a0a0a0a");
}

#[test]
fn hkdf_derived_keys_are_pinned() {
    let a = Account::from_seed([1; 32], "main", Policy::PerBoard, 3, 1_000);
    let (b, t) = ([5u8; 32], [6u8; 32]);
    let p = |k: SigningKey| h(&k.verifying_key().to_bytes());
    assert_eq!(p(key_for(&a, &b, Some(&t), Policy::Never, 5)), "916ec46f75a3649d3b75f99d48dd39ec6db4a1034be380a823a6f27960ae28e6");
    assert_eq!(p(key_for(&a, &b, Some(&t), Policy::PerBoard, 5)), "cd96317f572e15bd9be77986a784bee8a4fac590121456bf600e628a19e8e699");
    assert_eq!(p(key_for(&a, &b, Some(&t), Policy::PerThread, 5)), "ab110bf8140ec7fc72b1e43597e8431043657cb4940981ec03ae30bb4feb9791");
    assert_eq!(p(key_for(&a, &b, None, Policy::PerThread, 5)), "cd96317f572e15bd9be77986a784bee8a4fac590121456bf600e628a19e8e699");
    assert_eq!(p(key_for(&a, &b, None, Policy::TimeBased(7), 1_000 + 9 * 86_400)), "40a7b51c3e9944c62e57f7ec97fb9f9f28c4669350fa7a74dfa22ebecacfcafe");
    assert_eq!(p(alias_key(&a, "Cafe\u{301} ALIAS", &b, Some(&t), Policy::PerThread, 5)), "578bbd1a1fe2c96fccd2082a3ba9db5c862787e9d7ba69f972a658a70b3fb500");
    // the secret scalar itself (HKDF output), not just the public key
    assert_eq!(h(&key_for(&a, &b, None, Policy::Never, 5).to_bytes()), "d91aa2a928a004ab7e23fbcfef7cafd2d412985ef5d9dbd216e01a65b8ef5795");
}

fn accts() -> Vec<Account> {
    vec![
        Account::from_seed([1; 32], "main", Policy::PerBoard, 3, 1_000),
        Account::from_seed([2; 32], "spare", Policy::TimeBased(30), 0, 2_000),
        Account::from_seed([3; 32], "n\u{e9}", Policy::PerThread, 9, 3_000),
    ]
}

const JSON: &str = r#"[{"seed":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],"name":"main","policy":"PerBoard","epoch":3,"created":1000},{"seed":[2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2],"name":"spare","policy":{"TimeBased":30},"epoch":0,"created":2000},{"seed":[3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3],"name":"né","policy":"PerThread","epoch":9,"created":3000}]"#;
const BACKUP: &str = "cairn-acct-1:wH2L6saGJ0CJ6BOugozvT8Kw3SaYVuP-BIzKQ24Iykyxbh8Qiy4KhJgobIQUJnqByeXkkaO8F4BPXwOdrc6JugAKMAGoE4uiqYpv7rvnPnZF44ijzBrczt1LELnm975SiNpkjsg9r1BVdthyC11AUgRQ7L8CQDGuG1lCHyWBwmYr7jsQi627Im1RYO4hL_2io5oXXllQFGdkNaRltXRNMeAXZT32Duvlc_q8du-kx6QfpqREig";
const LOCK: &str = "cairn-lock-1:sgoR5GOeA4XpCGMDh282B5NYR9ZmgkI6cw2ezukb2aqq-bXwYcDmlNo3Vk4CULMZISy4aFdGlzmDnAhtXbhd7gLPk8o7I0uwhZfVOHl81496ODRXQGyr0E50ZeBmPPwjY0kOWbhNNeek4fEHBp7IsV7uLDqJ9OXa2scbM9g1ACnI0X0Jp26gGECz5ybXG7lkbabKBJ5XJrK9kweBYV6Ptyzgw20-0_agLeCoC99204SlYnTvWQ";

#[test]
fn accounts_json_is_pinned() {
    assert_eq!(serde_json::to_string(&accts()).unwrap(), JSON);
    assert_eq!(serde_json::from_str::<Vec<Account>>(JSON).unwrap(), accts());
}

/// The passphrase-lock seed file and the backup line are fixtures made by the old code:
/// argon2id key, XChaCha20-Poly1305 open, base64url (no padding) container, postcard plaintext.
#[test]
fn sealed_fixtures_from_the_old_code_still_open() {
    assert_eq!(backup::import(BACKUP, PW).unwrap(), accts());
    assert_eq!(backup::open_store(LOCK, PW).unwrap(), accts());
    assert!(backup::is_sealed_store(LOCK.as_bytes()));
    assert!(backup::import(BACKUP, "wrong password").is_err());
    assert!(backup::open_store(LOCK, "wrong password").is_err());
    // a line from one container does not open as the other (the prefix is the associated data)
    assert!(backup::open_store(BACKUP, PW).is_err());
    assert!(backup::import(LOCK, PW).is_err());
}

#[test]
fn outbox_entry_json_with_standard_base64_is_pinned() {
    let e = Entry { key: "d1".into(), title: "t".into(), text: "x".into(), meta: "m".into(), state: State::Queued, attempts: 2, event: Some(vec![0xfb, 0xff, 0xfe, 0x00, 0x01]), id: Some([0xab; 32]), created: 42 };
    let want = r#"{"key":"d1","title":"t","text":"x","meta":"m","state":"Queued","attempts":2,"event":"+//+AAE=","id":[171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171,171],"created":42}"#;
    assert_eq!(serde_json::to_string(&e).unwrap(), want);
    assert_eq!(serde_json::from_str::<Entry>(want).unwrap(), e);
    // an entry with no event reads back too (field is optional on disk)
    assert!(serde_json::from_str::<Entry>(r#"{"key":"k","title":"","text":"","meta":"","state":"Mining","attempts":0,"id":null,"created":1}"#).unwrap().event.is_none());
}

#[test]
fn base64_alphabets_padding_and_strictness_are_pinned() {
    use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
    use base64::Engine;
    let b = [0xfb, 0xff, 0xfe];
    assert_eq!(STANDARD.encode(b), "+//+");
    assert_eq!(URL_SAFE_NO_PAD.encode(b), "-__-");
    assert_eq!(STANDARD.encode([0xfb, 0xff]), "+/8=");
    assert_eq!(URL_SAFE_NO_PAD.encode([0xfb, 0xff]), "-_8");
    assert_eq!(STANDARD.encode([0xfb]), "+w==");
    assert_eq!(URL_SAFE_NO_PAD.encode([0xfb]), "-w");
    assert_eq!(STANDARD.decode("+/8=").unwrap(), [0xfb, 0xff]);
    assert_eq!(URL_SAFE_NO_PAD.decode("-_8").unwrap(), [0xfb, 0xff]);
    // strict: wrong alphabet, wrong padding, non-canonical trailing bits and stray characters fail
    assert!(URL_SAFE_NO_PAD.decode("-_8=").is_err());
    assert!(STANDARD.decode("+/8").is_err());
    assert!(URL_SAFE_NO_PAD.decode("+/8").is_err());
    assert!(STANDARD.decode("-_8=").is_err());
    assert!(URL_SAFE_NO_PAD.decode("-_9").is_err());
    assert!(URL_SAFE_NO_PAD.decode("-_8 ").is_err());
    assert!(URL_SAFE_NO_PAD.decode("!!!").is_err());
}

#[test]
fn sha256_known_answer() {
    assert_eq!(h(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

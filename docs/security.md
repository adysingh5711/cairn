# Cairn security and threat model

This file lists what Cairn protects, what it does not protect, and how we know. Each row names a constant (file and name) and a test that proves it. A claim with no test says so.

Paths are inside `core/rust-lib/`. The logic crate is `logic/src/`. The glue crate is `src/`. Run all tests with `cargo test` in `core/rust-lib`.

## What Cairn is

Cairn has no server. Each user keeps a full copy of the boards they follow. Posts are signed events. They travel over Logos Delivery. Anyone on the network can read them and send them.

## Who we defend against

| Attacker | What the attacker can do |
|---|---|
| A peer on the network | Send any bytes. Send forged requests. Send floods. Replay old events. |
| A forum member | Post under many keys. Try to look like another person. |
| A reader | Try to link an anonymous post to a person. |
| A thief of the device or the data folder | Read files on disk. |
| A thief of a backup line | Guess the password offline. |

We do not defend against a watcher of your network traffic (see "Network limits") or against malware on your device.

## 1. Signed events and forgery

Every event is signed with Ed25519. The signature is checked over the received bytes before the body is decoded. A flipped byte, a short event, a trailing byte or a wrong domain tag is refused.

| Limit or protection | Constant | Test |
|---|---|---|
| Signature covers domain tag, version and body | `DOMAIN`, `VERSION` in `logic/src/event.rs` | `any_flipped_byte_is_rejected`, `wrong_domain_is_rejected`, `wrong_version_and_shape_are_rejected` |
| Event is at most 8 KiB, body at most 6500 bytes | `MAX_EVENT_BYTES`, `MAX_BODY` in `event.rs` | `oversize_event_and_body_are_rejected`, `truncated_and_trailing_bytes_are_rejected` |
| Field caps (title 200, text 6000, alias 40, board name 64, description 500, reason 140, 8 moderators) | `MAX_TITLE`, `MAX_TEXT`, `MAX_ALIAS`, `MAX_BOARD_NAME`, `MAX_DESCRIPTION`, `MAX_REASON`, `MAX_MODS` in `event.rs` | `over_length_fields_are_rejected_at_the_cap_plus_one` |
| Unknown event kind is refused | `Body` variant order in `event.rs` | `unknown_body_variant_is_malformed` |
| Bad input from the network never reaches the replica | `Replica::insert_bytes` in `logic/src/replica.rs` | `bad_signature_and_garbage_are_rejected` (replica), `bad_input_is_dropped_and_counted_and_never_reaches_the_replica` (`src/net.rs`) |
| A forged event inside a signed Storage snapshot is still refused | `Replica` check on import in `logic/src/snapshot.rs` | `a_forged_event_in_a_consistent_bundle_is_rejected_by_the_replica` |

Edit and retract need the key that signed the target post. A board moderator key is needed for a hide. The reducer judges this after all events arrive, because the target can arrive late.

| Limit or protection | Where | Test |
|---|---|---|
| Only the author edits or retracts. Retract beats every edit. | `logic/src/reducer.rs` | `edit_only_by_the_author_and_last_edit_wins`, `retract_only_by_the_author_and_beats_every_edit` |
| A reply that names another board than its thread is not placed | `reducer.rs` | `a_reply_claiming_another_board_than_its_thread_is_not_placed` |

## 2. Replay and duplicates

An event id is the SHA-256 of its signed payload. The replica is a set keyed by id. A replayed event is a duplicate and changes nothing. A post that the outbox sends again keeps its bytes and id, so receivers drop the copy.

| Limit or protection | Constant or place | Test |
|---|---|---|
| Duplicate events are dropped by id | `Outcome::Duplicate` in `logic/src/replica.rs` | `dedupes_by_id` |
| A resend carries the same bytes and id | `logic/src/outbox.rs` | `offline_then_retry_resends_the_same_event`, `submit_is_idempotent_and_the_budget_gates_sends` |
| A crash during a send gives one post, not two | `outbox.rs` | `crash_mid_send_resends_once_not_twice` |
| Duplicates survive a restart without a second copy | `logic/src/persist.rs` | `parked_events_and_duplicates_survive_a_reload` |
| An event dated more than 5 minutes ahead waits until the clock catches up | `FUTURE_MS` in `replica.rs` | `future_event_waits_until_the_clock_catches_up` |
| Memory is bounded: 50,000 events, 64 MiB, 10,000 waiting, 1,000 boards | `Caps::default` in `replica.rs` | `caps_are_enforced` |

Limit: a replayed event is not an attack, because it is valid and already held. Cairn does not hide that an event exists. It only refuses to count it twice.

## 3. The three reply modes

Each post has a mode. The mode is a display claim. The signing key does the real work.

| Mode | Signing key | What other users see | What the event holds |
|---|---|---|---|
| As you (`Who::Uid`) | The identified key from your rotation policy | A short fingerprint of the key | The public key |
| Under a name (`Who::Alias`) with key id | The identified key | The name and the fingerprint | The public key and the name |
| Under a name, no key id | A separate alias key | The name only | The alias public key, not the identified key |
| Anonymous (`Who::Anonymous`) | A one-time random key | "Anonymous" | A throwaway public key |

What each mode reveals:

- "As you" links all your posts under the same key. The policy in section 4 sets how far that link reaches.
- "Under a name" with a key id links the name to your key for good. Anyone can see it.
- "Under a name" with no key id keeps the name apart from your identified key. The same alias on the same board links your posts to each other. It does not link them to your key.
- "Anonymous" links to nothing, in the data. Network timing can still link it (see "Network limits").
- Your own device knows which posts are yours (`mine.json`). Nobody else does.

| Protection | Constant or place | Test |
|---|---|---|
| Every mode round trips on threads and replies | `Who` in `event.rs` | `every_who_mode_roundtrips_on_thread_and_reply` |
| An alias with no key id carries no key bytes | `Who::Alias` in `event.rs` | `alias_without_uid_carries_no_uid_bytes` |
| The alias key is separate, normalised and scoped | `alias_key` in `logic/src/keys.rs` | `alias_key_is_separate_normalised_and_scoped` |
| Each mode shows the right author | `author` in `reducer.rs` | `who_modes_show_the_right_author` |
| Posts in all three modes show the right author in the glue | `src/forum.rs` | `posts_in_all_three_modes_show_the_right_author` |
| An anonymous post never uses the identified key, and each uses a new key | `one_time_key` in `keys.rs` | `anonymous_posts_use_different_keys_and_none_is_the_uid_key` |
| The identity preview shows the key the post really gets | `src/forum.rs` | `identity_preview_shows_the_key_the_post_really_gets_for_each_policy` |

## 4. Key rotation policies

An account is one 32-byte secret seed. Every signing key is derived from the seed with HKDF-SHA256. The salt is `logos:cairn:hkdf:1` (`SALT` in `keys.rs`). Two devices with the same seed derive the same keys.

| Policy (`Policy` in `keys.rs`) | One key per | Test |
|---|---|---|
| `Never` | account epoch | `same_inputs_same_key_and_policies_scope_correctly` |
| `PerBoard` (the default) | board and epoch | `same_inputs_same_key_and_policies_scope_correctly` |
| `PerThread` | thread and epoch. A new thread has no id yet, so its first post uses the board key. | `same_inputs_same_key_and_policies_scope_correctly` |
| `TimeBased(n)` | n days since the account was created (`DAY` is 86,400 s, and 0 counts as 1) | `time_based_rotates_on_day_boundaries_since_creation` |
| "Rotate now" (`Account::rotate`) | a new epoch for all policies | `manual_rotation_changes_keys` |

Other facts:

- Accounts do not share keys: `accounts_are_isolated`.
- Rotation does not change old posts. They keep their old key.
- A `Link` event lets an old key vouch for a new key. It is signed by both keys: `link_verifies_and_survives_the_wire`, `link_rejects_forgery`. The reducer does not act on `Link` events yet. They are verifiable data only.
- The seed never prints: `new_accounts_have_distinct_seeds_and_debug_hides_the_seed`.

## 5. One-time anonymous keys

`one_time_key` in `keys.rs` returns a fresh random key from the OS random source. It is never derived and never stored. When the key goes out of use, it wipes itself.

| Protection | Constant | Test |
|---|---|---|
| 50 one-time keys are all different | `one_time_key` | `anonymous_keys_always_differ` |
| An anonymous post waits a random 0 to 20 s before it goes out, so send time does not match write time | `ANON_JITTER_MS` in `logic/src/budget.rs` | `jitter_stays_in_range_and_anon_delay_is_zero_to_twenty_seconds`, `anonymous_posts_wait_a_random_delay_then_go_out_once` (`src/net.rs`) |
| Search does not index the key of an anonymous post | `logic/src/search.rs` | `search_follows_edits_retracts_and_mutes_and_hides_anonymous_keys` (`src/forum.rs`) |

Limit: a one-time key cannot edit or retract its post later. The key is gone. Cairn still marks the post as yours on your device.

## 6. Proof-of-work stamps

Each event carries a nonce inside the signed payload. The event id must start with a number of zero bits. The nonce is signed, so a stamp cannot move to other content. A board can raise the floor with its own `min_pow`. The replica uses the higher of the two numbers.

| Kind | Bits | Constant in `logic/src/pow.rs` |
|---|---|---|
| Thread or reply | 18 | `POST_BITS` |
| Anonymous thread or reply | 21 | `ANON_BITS` |
| New board | 23 | `BOARD_CREATE_BITS` |
| Edit or retract | 14 | `EDIT_BITS` |
| Moderator hide | 0 | `difficulty` returns 0 for `ModHide` |
| Link | 18 | `difficulty` uses `POST_BITS` |

An anonymous post costs 8 times the work of a plain post (21 minus 18 is 3 bits). Anonymous posts have no key to rate limit, so work stands in for it. The numbers are a tuning knob. `pow::calibrate` measures them on a device.

| Protection | Test |
|---|---|
| A stamp meets its bits and `verify` agrees | `stamp_meets_bits_and_verify_agrees` |
| An unstamped post fails. A stamp is bound to its content. | `unstamped_post_fails_and_stamp_is_bound_to_content` |
| Anonymous pays more than identified and alias | `anonymous_pays_more_than_identified_and_alias` |
| The anonymous floor is enforced | `anonymous_floor_is_enforced` |
| The replica refuses an unstamped event, or one below the board floor | `real_pow_check_rejects_an_unstamped_board`, `pow_below_the_boards_min_pow_is_rejected` |
| Adoption of a waiting event checks the stamp again against the board | `adoption_rechecks_pow_against_the_board` |

Limit: proof of work slows a flood. It does not stop a rich attacker with many cores. The network preset `logos.dev` has no RLN (rate limiting with a membership proof). Spam control is proof of work plus rate limits. This is weaker than RLN (`docs/decisions.md` D2).

## 7. Flood budgets and forged Have and Digest requests

Digest and Have messages are not signed. Anyone can send them. A forged request must never use up the room for our own posts, and it must cost us almost nothing.

Send side, in `logic/src/budget.rs`:

| Limit | Constant | Value |
|---|---|---|
| Own posts: burst, then rate, then window | `POST_BURST`, `POST_EVERY_MS`, `POST_PER_10MIN` | 3, one per 5 s, 20 per 10 min |
| Own posts, digests and re-serves together | `CEILING_PER_10MIN` | 60 per 10 min |
| Have and answers that peers cause | `SERVE_PER_10MIN` | 40 per 10 min (the two windows stay inside the RLN budget of 100 per 600 s) |
| Events in one answer | `MAX_ANSWER_EVENTS` | 50 |
| Answer rate and size | `ANSWER_EVERY_MS`, `ANSWER_BYTES_PER_MIN` | one per 10 s, 256 KiB per min |
| Have for one bucket and day | `HAVE_EVERY_MS` | once per minute |
| Store queries | `STORE_QUERIES_PER_HOUR` | 40 per hour |
| Storage snapshots | `SNAPSHOTS_PER_HOUR` | 12 per hour, one per board and day |

Intake side, before any work is done:

| Limit | Constant | Value (burst, then per second) |
|---|---|---|
| Incoming Digest, per topic | `DIGEST_IN_TOPIC` | 8, then 0.5 |
| Incoming Digest, all topics | `DIGEST_IN_GLOBAL` | 40, then 4 |
| Incoming Have, per topic | `HAVE_IN_TOPIC` | 5, then 0.2 |
| Incoming Have, all topics | `HAVE_IN_GLOBAL` | 10, then 0.5 |
| Incoming snapshot pointer | `REF_IN` | 20, then 0.2 |

Receive side. Events over a cap are dropped and counted:

| Limit | Constant | Value |
|---|---|---|
| Per author key | `KEY_PER_10MIN`, `KEY_PER_DAY` | 20 per 10 min, 200 per day |
| Per board | `BOARD_PER_MIN` | 300 per min |
| All boards | `GLOBAL_PER_MIN` | 600 per min |
| Tracked keys and boards | `KEYS_MAX`, `BOARDS_MAX` | 10,000 and 1,000 |

The per board and global receive numbers are our own choice. The architecture names no number for them.

| Protection | Test |
|---|---|
| Posts burst 3, then one per 5 s, then 20 per 10 min | `posts_burst_three_then_one_per_five_seconds_then_twenty_per_ten_minutes` |
| Buckets refill with an injected clock | `bucket_refills_with_the_injected_clock`, `window_slides` |
| Answers are capped by count, rate and bytes | `answers_are_capped_by_count_rate_and_bytes` |
| The publish ceiling binds own traffic. Store queries do not count. | `publish_ceiling_binds_own_traffic_and_store_queries_do_not_count` |
| Forged requests never take room from own posts | `forged_requests_never_take_room_from_own_posts` |
| Intake charges the global bucket only for messages it lets through | `intake_charges_the_global_bucket_only_for_messages_it_lets_through` |
| Receive caps drop and count per key, board and global | `receive_caps_drop_and_count_per_key_board_and_global` |
| Receive memory is bounded | `receive_memory_is_bounded` |
| Have is answered once per bucket, day and minute | `have_once_per_bucket_day_per_minute` |
| Two peers with the same events answer one Have only once | `matching_peer_digest_suppresses_ours_for_one_period_only`, `two_peers_that_hold_the_same_events_answer_one_have_only_once` (`src/net.rs`) |
| 50 nodes and 1,000 posts stay inside the budget | `fifty_nodes_and_a_thousand_posts_stay_inside_the_budget` |
| A flood of forged Have and Digest is capped and leaves the own post budget alone | `forged_have_and_digest_floods_are_capped_and_leave_the_own_post_budget_alone` (`src/net.rs`) |
| A flood of fake snapshot pointers cannot push out verified ones | `a_flood_of_fake_refs_cannot_push_out_verified_ones_and_one_board_gets_few_slots` (`src/net.rs`) |
| Wire lists are bounded (`MAX_DAYS` 45, `MAX_HAVE` 512) | `oversize_and_trailing_and_long_lists_are_rejected` (`logic/src/wire.rs`) |

Limit: a flood of fresh keys that each pay proof of work stays inside the per board and global caps. Past those caps, new events are dropped, so real posts can be dropped too. Convergence is only promised below the caps.

## 8. Outbox truthfulness

The UI never says a post is sent before it is sent. A post goes into a saved outbox first. The states are Queued, Sending, Sent, Failed and Refused.

| Limit | Constant in `logic/src/outbox.rs` | Value |
|---|---|---|
| Wait before a resend | `BACKOFF_MS` | 10 s, 30 s, 2 min, 10 min, 30 min (with `JITTER_PCT` of 20) |
| Tries before Failed | `MAX_ATTEMPTS` | 6 |
| A send with no answer goes back to Queued | `SENDING_TIMEOUT_MS` | 30 s |
| Drafts, pending posts, kept sent posts | `MAX_DRAFTS`, `MAX_PENDING`, `MAX_SENT` | 64, 256, 50 |
| Sent posts are kept for | `SENT_KEEP_MS` | 24 hours |

| Protection | Test |
|---|---|
| A refused post stays visible and is never retried by itself | `refused_stays_visible_and_is_never_retried_by_itself` |
| A lost node is a retry, not a refusal | `lost_node_is_a_retry_not_a_refusal` |
| A send with no answer goes back to Queued | `sending_with_no_answer_goes_back_to_queued_after_the_timeout` |
| Lost send events never leave an entry stuck in Sending | `lost_send_events_never_leave_an_entry_sending` |
| The backoff schedule is exact, and a user retry works after 6 tries | `backoff_schedule_jitter_and_user_retry_after_six` |
| A post whose send events are lost turns Sent once it comes back from the network | `a_post_whose_send_events_are_lost_turns_sent_when_it_comes_back` (`src/net.rs`) |
| A post made offline waits, then goes out with the same id | `a_post_made_offline_waits_in_the_outbox_then_goes_out_with_the_same_id` (`src/net.rs`) |
| Drafts and pending posts survive a restart | `restart_restores_drafts_and_pending` |
| A torn log tail does not lose saved state | `log_survives_a_torn_tail_and_compacts_without_losing_state` |
| A sent post cannot be discarded | `a_sent_entry_cannot_be_discarded_and_keeps_its_post` (`src/forum.rs`) |

Limit: "Sent" means the post came back to us from the network, or Delivery reported the send. It does not mean that a given reader has it.

## 9. The seed file and the optional passphrase lock

The seeds of your accounts sit in `accounts.json` in the data folder. The lock is off by default. With the lock off, the file is plain JSON and it is not encrypted. With the lock on, the file is one sealed line that starts with `cairn-lock-1:`.

What Cairn does with the lock off:

- Cairn writes the file in four steps (`write_atomic` in `logic/src/persist.rs`). It writes a temporary file. It flushes it. It sets mode 0600 on Unix. It renames it over the old file. Only your user can read it.
- A file that exists but does not parse is an error. Cairn does not start empty, because an empty start overwrites the seeds (`Forum::open` in `src/forum.rs`).
- The account list that the UI receives never holds seeds (`accounts_list` in `src/forum.rs`).

What the lock does (`lock_set`, `lock_clear`, `unlock`, `lock_now` in `src/forum.rs`):

- `lock_set` seals the file under a passphrase of at least 8 characters. It uses the same sealing as the backup in section 10: Argon2id and XChaCha20-Poly1305 (`seal_store` in `logic/src/backup.rs`). The prefix `cairn-lock-1:` is bound to the data, so a backup line cannot pass for a sealed file.
- The write is atomic. A crash leaves the old file or the new one.
- On start, a sealed file puts the app in the locked state. Cairn does not read any seed. `changes` reports `"locked":true` so the UI can show an unlock screen.
- While locked, every call that needs a key fails with the error code `locked`. This covers posts, edits, retracts, new boards, the account list, new and rotated accounts, backups and the identity preview. A refused post leaves no outbox entry. Posts that were still mining when the app stopped wait. They start again after `unlock`.
- A wrong passphrase fails with the code `wrong_passphrase`. Cairn only reads the file to check it, so the file does not change.
- `lock_now` drops the seeds and the passphrase from memory. Their buffers are zeroed when they are dropped.
- `lock_clear` returns to the plain file. It needs the right passphrase.
- Cairn never logs a passphrase.

What the lock does not protect:

- Memory while the app is unlocked. The seeds are in memory. The passphrase is also in memory, because Cairn reseals the file each time an account changes.
- A post that is being mined when you lock keeps its one signing key until the mining ends. This takes seconds.
- A weak passphrase. An attacker with a copy of the file can guess offline. Argon2id makes each guess slow. It does not make a short passphrase safe.
- Malware that runs as you while the app is unlocked. It can read memory.
- A person who sees your network traffic. The lock does not hide your IP address (see "Network limits").
- Posts and boards. They are public by design. The lock only covers the seeds.
- With the lock off, anyone who can read your data folder can read your seeds and sign as you. A copy of the folder in a cloud backup or a disk image carries them.

What tests cover:

| Protection | Test |
|---|---|
| A wrong passphrase fails, the right one opens, a backup line is not a sealed file | `store_roundtrips_wrong_passphrase_fails_and_a_backup_line_is_not_a_store` (`logic/src/backup.rs`) |
| A file with no lock opens as before | `a_store_with_no_lock_opens_as_before` (`src/forum.rs`) |
| A locked store refuses posts and key use. A wrong passphrase does not change the file | `a_locked_store_refuses_posts_and_keys_but_a_wrong_passphrase_changes_nothing` (`src/forum.rs`) |
| A restart comes up locked. `unlock` opens it. `lock_clear` returns to plain | `a_restart_comes_up_locked_then_opens_and_lock_clear_returns_to_plain` (`src/forum.rs`) |
| Accounts reload after a restart | `restart_reloads_accounts_posts_drafts_and_mutes` (`src/forum.rs`) |
| The atomic write leaves no temporary file | `local_list_roundtrips_and_atomic_write_leaves_no_temp` (`logic/src/persist.rs`) |

No test checks the 0600 mode or that memory is clear after `lock_now`. We state both from the code. The UI for the lock is a later slice (A11 in `docs/idea-docs/remaining-work.md`).

## 10. Password-sealed backup

You can export all accounts as one line. The line starts with `cairn-acct-1:`. It holds the salt, the nonce and the sealed data. The plaintext is every account: seed, name, policy, epoch and creation time.

| Part | Choice | Constant in `logic/src/backup.rs` |
|---|---|---|
| Key derivation | Argon2id version 0x13, 64 MiB memory, 3 passes, 1 lane, 32-byte key | set in `cipher` |
| Sealing | XChaCha20-Poly1305 | `NONCE` is 24 bytes |
| Salt | random | `SALT` is 16 bytes |
| Bound data | the version prefix is the associated data | `VERSION` |
| Password length | at least 8 characters | `MIN_PASSWORD` |
| Accounts in one backup | at most 64 | `MAX_ACCOUNTS` |

| Protection | Test |
|---|---|
| Seeds, names and rotation state survive the trip | `roundtrip_keeps_seeds_names_and_rotation_state` |
| Two exports differ (new salt and nonce) and both open | `two_exports_differ_but_both_open` |
| A wrong password fails | `wrong_password_fails` |
| A change to any byte fails | `tamper_fails_everywhere` |
| Bad shapes are refused | `bad_shapes_are_refused` |
| Trailing bytes and over-cap counts are refused | `strict_decode_rejects_trailing_bytes_and_over_cap` |
| A backup opens in a fresh data folder | `backup_roundtrip_into_a_fresh_data_dir` (`src/forum.rs`) |

Limit: the password is the only defence. A thief of the line can try passwords offline. Argon2id makes each try cost 64 MiB and about 3 passes of work, but a short or common password still falls. Use a long phrase. Cairn checks only the length, not the strength.

## 11. Moderator hide and local mute

A board has a list of moderator keys, set in the board creation event. The creator is a moderator. A `ModHide` event from a moderator key hides a post in that board. The hide is soft. The text stays in the replica. The reader decides whether to show hidden posts. A hide needs no proof of work.

| Protection | Test |
|---|---|
| Only board moderators hide, and only inside their own board | `mod_hide_only_by_board_mods_and_only_inside_their_board` |
| The board creator is a moderator | `the_board_creator_is_a_moderator` (`src/forum.rs`) |
| Muting a key blanks its posts, also for anonymous posts | `muting_a_key_blanks_its_posts_and_works_for_anonymous_ones` |
| A mute survives a restart | `mute_hides_text_and_survives_restart`, `unmute_restores_the_text_lists_mutes_and_survives_restart` (`src/forum.rs`) |

Limits:

- Moderation cannot delete. Every peer keeps the event. A hide is a label, not removal.
- The moderator list is fixed at board creation. It holds at most 8 keys (`MAX_MODS`). A board whose moderator key leaks cannot change the list.
- A mute is local and private. It is never published. It works on one key. An author who rotates keys escapes a mute. An anonymous poster gets a new key each time.

## 12. The alias look-alike rule

An alias can pose as someone else. Commit `b78b410` added two refusals and one clean step.

| Rule | Place | Test |
|---|---|---|
| Refuse a name that reads as "Anonymous", ignoring case, spaces and punctuation | `alias_problem` in `event.rs` | `alias_problem_refuses_anonymous_look_alikes_in_any_case` |
| Refuse a name of 8 or more hex digits, because it reads as a key fingerprint | `alias_problem` in `event.rs` | `alias_problem_refuses_eight_or_more_hex_digits` |
| Strip control and bidi characters and trim the ends | `clean_alias` in `event.rs` | `clean_alias_strips_bidi_and_control_characters` |
| The glue cleans an alias on create and on display | `src/forum.rs` | `alias_with_bidi_or_control_characters_is_stored_clean` |
| Old events with look-alike aliases still decode as they were signed | `event.rs` | `old_events_with_look_alike_aliases_still_decode` |

Limits:

- The rule runs on create and on display. It does not run on decode. A peer that runs other code can still sign a look-alike alias. Your device shows it cleaned, but it does not hide it.
- The rule does not stop an alias that copies another person's alias. Two people can use the same alias. An alias is a name, not an identity. Only the key proves who wrote a post.
- No glue test calls the refusal path in `src/forum.rs`. The rule itself is tested in `event.rs`.

## 13. Network limits

Cairn does not hide your IP address. Posts travel over Logos Delivery. Cairn asks Delivery for mix routing set to "Preferred" (`config_is_plain_delivery_with_mix_preferred` in `logic/src/lib.rs`). If mix is not usable, Delivery uses the plain path. The setting is not "Required". We did not test that mix routing carried our posts. The README and `docs/decisions.md` D4 say the same.

What this means:

- A peer you connect to can see your IP address.
- A watcher of the network can see that your IP address uses Cairn. Timing can link an anonymous post to the sender, even with the 0 to 20 s delay in section 5.
- Anonymous means "no key links the post to your account". It does not mean "no network observer can find you".

Other network limits:

- Peers see the topic of every board you follow. A topic is a name for a board. Nobody has to read a post to see that you read a board.
- Posts are not encrypted. Anyone who knows a board topic can read the board. Cairn has no private boards.
- The preset is `logos.dev` (`PRESET` in `logic/src/lib.rs`).

## 14. Storage as best effort

Storage snapshots are optional. One signed snapshot per board and day goes to Logos Storage. A node with no history can recover from it. Nobody promises that a snapshot stays online. A late node must not rely on Storage alone. Delivery backfill, the Store query and peer digests fill the gaps too.

| Limit | Constant | Value |
|---|---|---|
| Snapshot size | `MAX_SNAPSHOT` in `logic/src/snapshot.rs` | 128 KiB |
| Part size and part count | `CHUNK`, `MAX_PARTS` | 8 KiB and 16 |
| Manifest size | `MAX_MANIFEST` | 4096 bytes |
| Events in a snapshot | `MAX_EVENTS` | 8192 |
| Store look-back | `SPAN_MAX_MS` in `logic/src/store.rs` | 48 hours |
| Store pages | `PAGE_MAX`, `PAGES_MAX` | 100 events, 5 pages |

| Protection | Test |
|---|---|
| A tampered snapshot or a wrong pointer is refused | `a_tampered_snapshot_or_a_wrong_pointer_is_refused` |
| A snapshot goes through the replica, so it cannot add a forged event | `import_goes_through_the_replica_and_converges`, `a_forged_event_in_a_consistent_bundle_is_rejected_by_the_replica` |
| Bombs, duplicates and oversize bundles are refused | `duplicates_and_oversize_and_bombs_are_refused`, `manifest_bombs_oversize_duplicates_and_bad_shapes_are_refused` |
| One byte over the max size is refused | `a_max_size_snapshot_is_16_parts_and_one_byte_more_is_refused` |
| A tampered part or a lying manifest is refused | `a_tampered_part_or_a_lying_manifest_is_refused` |
| A tampered blob imports nothing and is not retried | `a_tampered_blob_imports_nothing_and_is_not_retried` (`src/net.rs`) |
| A missing holder is retried with backoff | `a_missing_holder_is_retried_with_backoff_until_one_is_online` (`src/net.rs`) |
| A bogus pointer does not silence a node that holds the day | `a_bogus_ref_does_not_silence_a_node_that_holds_the_day` (`src/net.rs`) |
| The Store look-back is capped at 48 hours | `since_is_capped_at_48_hours` (`logic/src/store.rs`) |
| A late node recovers from the Store, then follows live | `a_late_node_catches_up_from_the_store_then_follows_live_and_replies_come_back` (`src/net.rs`) |
| A node with no history recovers from a snapshot alone | `a_snapshot_is_published_once_and_a_node_with_no_history_recovers_from_it_alone` (`src/net.rs`) |

Limits:

- A snapshot is checked by content, not by who made it. Anyone can publish a snapshot. The replica checks each event inside it, so a bad snapshot cannot add a forged event. It can only be useless.
- A snapshot is cut at the size cap. A very busy day keeps the board and the newest events. Older ones fall out.
- The real-network proof of Storage is not done. The README lists it under "What is not proven".

## What is not covered

- Malware on your device. A key logger reads everything.
- A watcher of the network (section 13).
- A leak of the data folder (section 9) until the passphrase lock ships.
- A weak backup password (section 10).
- A moderator who abuses the hide. Readers can choose to show hidden posts.
- Private boards. Cairn has none.
- Deletion. Nothing is ever removed from other peers.

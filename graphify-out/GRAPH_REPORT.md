# Graph Report - forum-app-logos  (2026-11-13)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 1575 nodes · 3773 edges · 70 communities (50 shown, 20 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 138 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `fc6f7954`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- forum.rs
- outbox.rs
- logic/src/lib.rs
- snapshot.rs
- Replica
- event.rs
- keys.rs
- link.rs
- CairnCoreModule
- Wirelink
- Core.js
- Cairn
- search.rs
- persist.rs
- net.rs
- CLAUDE.md (project instructions)
- budget.rs
- reducer.rs
- backup.rs
- store_blob.rs
- Format.js
- .new
- core/metadata.json
- sync.rs
- fetch
- ui/metadata.json
- store.rs
- Budget
- Fake
- pow.rs
- Value
- unread.rs
- snapshot-e2e.sh
- Blobs
- wire.rs
- convergence.rs
- fifty_nodes_and_a_thousand_posts_stay_inside_the_budget
- check-lgx-manifest.py
- forum-e2e.sh
- .new
- Body
- DecodeError
- returning-user.sh
- rust-lib/src/lib.rs
- submit
- storage-two-node.sh
- late-joiner.sh
- two-node.sh
- Mutex
- real-run.sh
- history-node.sh
- .heard
- Drop
- wins.swift
- cairn_logic
- Build the packages
- Install check without the GUI (lgpm)
- Build the local test catalog
- lib-host.sh
- qmltest.sh
- ui-shots.sh
- Release all modules workflow issue

## God Nodes (most connected - your core abstractions)
1. `Forum` - 75 edges
2. `Cairn` - 55 edges
3. `new_key()` - 46 edges
4. `CairnCoreModule` - 45 edges
5. `guard()` - 45 edges
6. `j()` - 44 edges
7. `call()` - 41 edges
8. `sign()` - 37 edges
9. `Outbox` - 34 edges
10. `Replica` - 34 edges

## Surprising Connections (you probably didn't know these)
- `Royal minimalism UI direction` --conceptually_related_to--> `ui/icons/cairn.png (app icon, flat slate-blue square)`  [AMBIGUOUS]
  CLAUDE.md → ui/icons/cairn.png
- `Decisions already made by the user` --references--> `D4 IP privacy: mix routing Preferred plus send jitter`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `Decisions already made by the user` --references--> `D7 Catalog install chain: no known issue, verify in M0`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `D1 Name: app Cairn, modules cairn_core and cairn_ui` --references--> `CairnCorePlugin CMake project (Rust-backed Logos module)`  [INFERRED]
  docs/decisions.md → core/CMakeLists.txt
- `D1 Name: app Cairn, modules cairn_core and cairn_ui` --references--> `Cairn private forum on Logos (LP-0026)`  [INFERRED]
  docs/decisions.md → README.md

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Cairn decision log entries D1 to D7** — docs_decisions_d1_name, docs_decisions_d2_network, docs_decisions_d3_late_joiners, docs_decisions_d4_ip_privacy, docs_decisions_d5_testnet_04, docs_decisions_d6_ui_path, docs_decisions_d7_catalog_install [EXTRACTED 1.00]
- **logos.dev network decision and its M0 evidence** — claude_user_decisions, docs_decisions_d2_network, docs_m0_findings_delivery_module [INFERRED 0.85]

## Communities (70 total, 20 thin omitted)

### Community 0 - "forum.rs"
Cohesion: 0.05
Nodes (71): a_draft_id_makes_one_post_and_clears_the_draft(), a_locked_store_refuses_posts_and_keys_but_a_wrong_passphrase_changes_nothing(), a_restart_comes_up_locked_then_opens_and_lock_clear_returns_to_plain(), a_sent_entry_cannot_be_discarded_and_keeps_its_post(), a_stopped_mining_entry_is_mined_again_after_restart(), a_store_with_no_lock_opens_as_before(), accounts_file(), acct_id() (+63 more)

### Community 1 - "outbox.rs"
Cohesion: 0.06
Nodes (58): a_discarded_entry_stays_gone_after_a_restart(), a_refused_entry_does_not_block_the_next_but_a_retry_does(), BACKOFF_MS, backoff_schedule_jitter_and_user_retry_after_six(), bad_record_and_unreadable_dir(), caps(), COMPACT_MIN, crash_mid_send_resends_once_not_twice() (+50 more)

### Community 2 - "logic/src/lib.rs"
Cohesion: 0.05
Nodes (41): config_is_plain_delivery_with_mix_preferred(), DEFAULT_TOPIC, delivery_cfg(), DELIVERY_TIMEOUT, failed_node_started_records_error_and_moves_on(), failure_waits_then_retries_and_lost_node_restarts(), idle_until_begin_then_walks_to_ready(), inbox_filters_topic_dedupes_and_drains() (+33 more)

### Community 3 - "snapshot.rs"
Cohesion: 0.08
Nodes (50): sha256(), deserialize(), a_big_day_is_cut_at_the_cap_keeping_the_board_and_the_newest(), a_forged_event_in_a_consistent_bundle_is_rejected_by_the_replica(), a_max_size_snapshot_is_16_parts_and_one_byte_more_is_refused(), a_snapshot_is_one_day_of_one_board_newest_first_and_deterministic(), a_tampered_part_or_a_lying_manifest_is_refused(), a_tampered_snapshot_or_a_wrong_pointer_is_refused() (+42 more)

### Community 4 - "Replica"
Cohesion: 0.09
Nodes (29): adoption_rechecks_pow_against_the_board(), bad_signature_and_garbage_are_rejected(), board(), Caps, caps_are_enforced(), dedupes_by_id(), floor(), future_event_waits_until_the_clock_catches_up() (+21 more)

### Community 5 - "event.rs"
Cohesion: 0.09
Nodes (42): alias(), alias_without_uid_carries_no_uid_bytes(), any_flipped_byte_is_rejected(), clean_alias(), DOMAIN, Event, every_body_kind_roundtrips(), every_who_mode_roundtrips_on_thread_and_reply() (+34 more)

### Community 6 - "keys.rs"
Cohesion: 0.09
Nodes (35): Account, accounts_are_isolated(), acct(), alias_key(), alias_key_is_separate_normalised_and_scoped(), anonymous_keys_always_differ(), B1, B2 (+27 more)

### Community 7 - "link.rs"
Cohesion: 0.08
Nodes (19): err_json(), create(), delivered(), delivered_once(), info(), listen(), LISTENING, Live (+11 more)

### Community 9 - "Wirelink"
Cohesion: 0.11
Nodes (6): backoff(), Forum, pump(), rand(), tick(), Wirelink

### Community 10 - "Core.js"
Cohesion: 0.09
Nodes (41): accountCreate(), accountRotate(), accountsList(), backupExport(), backupImport(), boardCreate(), boardsList(), boardView() (+33 more)

### Community 12 - "search.rs"
Cohesion: 0.10
Nodes (24): a_board_limits_the_results_and_there_are_at_most_fifty(), clip(), Doc, edit_retract_and_hide_replace_or_remove_entries(), Hit, id(), ids(), Index (+16 more)

### Community 13 - "persist.rs"
Cohesion: 0.11
Nodes (22): CTR_BITS, Hlc, monotonic_when_clock_stalls_or_goes_back(), observe_pulls_ahead_of_remote(), a_removed_event_stays_gone_after_a_rewrite_and_reload(), a_torn_tail_is_cut_at_every_possible_length_and_appends_continue(), Dir, events() (+14 more)

### Community 14 - "net.rs"
Cohesion: 0.09
Nodes (32): a_flood_of_fake_refs_cannot_push_out_verified_ones_and_one_board_gets_few_slots(), admit(), Bad, CATCHUP_AFTER_MS, CATCHUP_MARGIN_MS, GIVE_UP_CHECK, GIVE_UP_IMPORT, is_anon() (+24 more)

### Community 15 - "CLAUDE.md (project instructions)"
Cohesion: 0.06
Nodes (21): CLAUDE.md (project instructions), Agent roles (worker, fixer, architecture, graph update, research), CairnCorePlugin CMake project (Rust-backed Logos module), Catalog install chain, Basecamp (LogosBasecamp), cairn_core, cairn_ui, delivery_module (+13 more)

### Community 16 - "budget.rs"
Cohesion: 0.05
Nodes (32): ACTIVE_MS, ANON_JITTER_MS, ANSWER_BYTES_PER_MIN, ANSWER_EVERY_MS, ANSWER_WAIT_MS, BOARD_PER_MIN, BOARDS_MAX, CEILING_PER_10MIN (+24 more)

### Community 17 - "reducer.rs"
Cohesion: 0.17
Nodes (23): Key, a_reply_claiming_another_board_than_its_thread_is_not_placed(), Author, Alias, Anonymous, Uid, BoardView, edit_only_by_the_author_and_last_edit_wins() (+15 more)

### Community 18 - "backup.rs"
Cohesion: 0.11
Nodes (23): accts(), cipher(), export(), import(), MAX_ACCOUNTS, MIN_PASSWORD, NONCE, NOT_BACKUP (+15 more)

### Community 19 - "store_blob.rs"
Cohesion: 0.07
Nodes (23): a_job_without_a_data_dir_ends_in_error_not_a_hang(), CACHE_AGE, CHUNK, DIR, DOWNLOAD, GRACE, LOCAL, MAX_BLOB (+15 more)

### Community 20 - "Format.js"
Cohesion: 0.09
Nodes (21): age(), ago(), backupError(), clip(), countText(), errorText(), esc(), failLine() (+13 more)

### Community 21 - ".new"
Cohesion: 0.23
Nodes (24): a_bogus_ref_does_not_silence_a_node_that_holds_the_day(), a_history_node_fetches_every_snapshot_and_announces_nothing_extra(), a_late_node_catches_up_from_the_store_then_follows_live_and_replies_come_back(), a_missing_holder_is_retried_with_backoff_until_one_is_online(), a_post_made_offline_waits_in_the_outbox_then_goes_out_with_the_same_id(), a_post_whose_send_events_are_lost_turns_sent_when_it_comes_back(), a_snapshot_is_published_once_and_a_node_with_no_history_recovers_from_it_alone(), a_tampered_blob_imports_nothing_and_is_not_retried() (+16 more)

### Community 22 - "core/metadata.json"
Cohesion: 0.07
Nodes (26): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, codegen, rust, dependencies (+18 more)

### Community 23 - "sync.rs"
Cohesion: 0.15
Nodes (19): ask_for_days_the_peer_has_and_we_differ_on(), board_topic(), classify_send_error(), day(), DAY_MS, days_to_ask(), digest(), digest_counts_per_day_and_ignores_old_days() (+11 more)

### Community 24 - "fetch"
Cohesion: 0.17
Nodes (15): a_first_stall_is_retried_for_uploads_and_downloads(), a_part_that_stalls_is_retried_and_one_that_never_comes_gives_up_and_resumes_later(), fetch(), hex(), Mem, Parts, parts_round_trip_with_pauses_between_uploads_and_progress(), pointer_for() (+7 more)

### Community 25 - "ui/metadata.json"
Cohesion: 0.09
Nodes (21): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, dependencies, description, display_name (+13 more)

### Community 26 - "store.rs"
Cohesion: 0.13
Nodes (13): b64(), Page, page_decodes_payload_and_marks_source(), PAGE_MAX, PAGES_MAX, parse_page(), QUERY_TIMEOUT_MS, request() (+5 more)

### Community 27 - "Budget"
Cohesion: 0.20
Nodes (6): Budget, Counters, jitter(), Sched, Window, window_slides()

### Community 28 - "Fake"
Cohesion: 0.13
Nodes (5): Msg, Bus, events_sent(), Fake, refs_sent()

### Community 29 - "pow.rs"
Cohesion: 0.18
Nodes (14): ANON_BITS, anonymous_floor_is_enforced(), anonymous_pays_more_than_identified_and_alias(), BOARD_CREATE_BITS, calibrate(), difficulty(), EDIT_BITS, leading_zero_bits() (+6 more)

### Community 30 - "Value"
Cohesion: 0.21
Nodes (12): base(), CALL, Client, config_gets_own_data_dir_and_env_wins(), Events, node_config(), PluginProxy, raw() (+4 more)

### Community 31 - "unread.rs"
Cohesion: 0.19
Nodes (9): a_saved_file_round_trips_and_garbage_is_empty(), marks_only_move_forward_and_the_maps_are_bounded(), MAX_BOARDS, MAX_THREADS, post(), ReadState, thread(), Unread (+1 more)

### Community 32 - "snapshot-e2e.sh"
Cohesion: 0.23
Nodes (13): call(), cleanup(), ctl(), down(), has_board(), has_thread(), ready(), recover() (+5 more)

### Community 33 - "Blobs"
Cohesion: 0.21
Nodes (7): Blobs, get_test(), JOB_SEQ, keep_file(), note_bring_up(), put_test(), spawn_job()

### Community 34 - "wire.rs"
Cohesion: 0.15
Nodes (12): MAX_DAYS, MAX_HAVE, MAX_WIRE, oversize_and_trailing_and_long_lists_are_rejected(), Wire, Event, Have, SnapshotRef (+4 more)

### Community 35 - "convergence.rs"
Cohesion: 0.29
Nodes (10): a_replica_merged_from_two_halves_equals_one_fed_everything(), any_delivery_order_with_duplicates_gives_the_same_state(), delivery(), feed(), floor(), history(), mined(), NOW (+2 more)

### Community 36 - "fifty_nodes_and_a_thousand_posts_stay_inside_the_budget"
Cohesion: 0.24
Nodes (4): Bucket, fifty_nodes_and_a_thousand_posts_stay_inside_the_budget(), forged_requests_never_take_room_from_own_posts(), Intake

### Community 37 - "check-lgx-manifest.py"
Cohesion: 0.23
Nodes (6): annotate(), emit(), fmt(), main(), read_manifest(), summary()

### Community 38 - "forum-e2e.sh"
Cohesion: 0.27
Nodes (12): call(), ctl(), down(), has_board(), has_reply(), has_thread(), outbox_state(), ready() (+4 more)

### Community 39 - ".new"
Cohesion: 0.16
Nodes (10): answers_are_capped_by_count_rate_and_bytes(), bucket_refills_with_the_injected_clock(), digest_is_due_at_open_then_every_period_and_faster_when_active(), have_once_per_bucket_day_per_minute(), intake_charges_the_global_bucket_only_for_messages_it_lets_through(), one_snapshot_per_board_and_day_and_twelve_an_hour(), posts_burst_three_then_one_per_five_seconds_then_twenty_per_ten_minutes(), publish_ceiling_binds_own_traffic_and_store_queries_do_not_count() (+2 more)

### Community 40 - "Body"
Cohesion: 0.15
Nodes (13): Body, BoardCreate, Edit, Link, ModHide, Reply, Retract, Thread (+5 more)

### Community 41 - "DecodeError"
Cohesion: 0.15
Nodes (13): decode(), DecodeError, BadDomain, BadKey, BadShape, BadSig, BadVersion, BodyTooLong (+5 more)

### Community 42 - "returning-user.sh"
Cohesion: 0.30
Nodes (12): call(), ctl(), down(), has_board(), has_reply(), has_thread(), outbox_state(), ready() (+4 more)

### Community 44 - "submit"
Cohesion: 0.32
Nodes (7): Done, Get, Put, submit(), submit_get(), submit_put(), take_done()

### Community 45 - "storage-two-node.sh"
Cohesion: 0.54
Nodes (7): call(), ctl(), down(), fail(), job(), storage-two-node.sh script, up()

### Community 46 - "late-joiner.sh"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), late-joiner.sh script, up()

### Community 47 - "two-node.sh"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), two-node.sh script, up()

### Community 48 - "Mutex"
Cohesion: 0.33
Nodes (4): JOBS, PROGRESS, SERIAL, STATUS

### Community 49 - "real-run.sh"
Cohesion: 0.60
Nodes (3): launch(), real-run.sh script, shot()

### Community 51 - "history-node.sh"
Cohesion: 1.00
Nodes (3): call(), ctl(), history-node.sh script

### Community 53 - "Drop"
Cohesion: 0.67
Nodes (3): Drop, Board, Global

### Community 56 - "cairn_logic"
Cohesion: 0.67
Nodes (3): cairn_core, cairn_logic, cairn_logic-fuzz

## Ambiguous Edges - Review These
- `ui/icons/cairn.png (app icon, flat slate-blue square)` → `Royal minimalism UI direction`  [AMBIGUOUS]
  CLAUDE.md · relation: conceptually_related_to

## Knowledge Gaps
- **288 isolated node(s):** `Node key not set risk`, `Still manual items`, `Build the packages`, `lgpm package manager`, `Install check without the GUI (lgpm)` (+283 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 493 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **20 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **What is the exact relationship between `ui/icons/cairn.png (app icon, flat slate-blue square)` and `Royal minimalism UI direction`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `Cairn` connect `Cairn` to `forum.rs`, `CairnCoreModule`, `rust-lib/src/lib.rs`, `.new`, `.on_context_ready`?**
  _High betweenness centrality (0.070) - this node is a cross-community bridge._
- **Are the 32 inferred relationships involving `new_key()` (e.g. with `link_rejects_forgery()` and `one_time_key()`) actually correct?**
  _`new_key()` has 32 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Node key not set risk`, `Still manual items`, `Build the packages` to the rest of the system?**
  _288 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `forum.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05356081826670062 - nodes in this community are weakly interconnected._
- **Why does `Forum` connect `forum.rs` to `outbox.rs`, `Replica`, `keys.rs`, `Wirelink`, `search.rs`, `persist.rs`, `net.rs`, `unread.rs`?**
  _High betweenness centrality (0.056) - this node is a cross-community bridge._
- **Should `outbox.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.055412371134020616 - nodes in this community are weakly interconnected._
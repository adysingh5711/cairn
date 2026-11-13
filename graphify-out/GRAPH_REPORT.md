# Graph Report - forum-app-logos  (2026-11-14)

## Corpus Check
- 28 files · ~101,824 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 1589 nodes · 3772 edges · 74 communities (50 shown, 24 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 125 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Forum Board View
- Outbox Retry Queue
- Core Store and Decoding
- Delivery Config
- Snapshot Transfer
- Replica Sync Rules
- Account Keys
- Alias and Event Model
- Core Module Accounts API
- Core JS Bindings
- Cairn Module Facade
- Hybrid Logical Clock
- Forum Node Network
- Network Admission Limits
- Project Agent Rules
- Unread Tracking
- Anonymous Budget and Rate
- Search Index
- Reducer Authorship Keys
- Backup Crypto
- Blob Store Jobs
- Display Formatting JS
- Module Build Metadata
- Sync Protocol
- Late Joiner Scenarios
- Test Bus and Fakes
- UI Build Metadata
- Proof of Work
- Blob Transfer Retries
- Publish Budget
- Snapshot E2E Script
- Holder Dial and Fetch
- Token Bucket
- Convergence Tests
- Manifest Check Script
- Forum E2E Script
- Decode Errors
- Returning User Script
- Blob Download and Keep
- Board Command Bodies
- Client Bring-up
- Digest Timing
- Blob Progress Events
- Message Pump
- Module Panic Safety
- Storage Two-Node Script
- Late Joiner Script
- Two-Node Script
- Receive Memory Caps
- Repin Check Script
- Real Run Script
- History Node Script
- macOS Window Shots
- Core Crates
- Store Retention Script
- Build Docs
- Install Check Docs
- Local Catalog Docs
- QML Test Script
- UI Screenshot Script
- Release Workflow Issue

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

## Communities (74 total, 24 thin omitted)

### Community 0 - "Forum Board View"
Cohesion: 0.05
Nodes (71): a_draft_id_makes_one_post_and_clears_the_draft(), a_locked_store_refuses_posts_and_keys_but_a_wrong_passphrase_changes_nothing(), a_restart_comes_up_locked_then_opens_and_lock_clear_returns_to_plain(), a_sent_entry_cannot_be_discarded_and_keeps_its_post(), a_stopped_mining_entry_is_mined_again_after_restart(), a_store_with_no_lock_opens_as_before(), accounts_file(), acct_id() (+63 more)

### Community 1 - "Outbox Retry Queue"
Cohesion: 0.06
Nodes (58): a_discarded_entry_stays_gone_after_a_restart(), a_refused_entry_does_not_block_the_next_but_a_retry_does(), BACKOFF_MS, backoff_schedule_jitter_and_user_retry_after_six(), bad_record_and_unreadable_dir(), caps(), COMPACT_MIN, crash_mid_send_resends_once_not_twice() (+50 more)

### Community 2 - "Core Store and Decoding"
Cohesion: 0.06
Nodes (30): b64(), Page, page_decodes_payload_and_marks_source(), PAGE_MAX, PAGES_MAX, parse_page(), QUERY_TIMEOUT_MS, request() (+22 more)

### Community 3 - "Delivery Config"
Cohesion: 0.05
Nodes (42): config_is_plain_delivery_with_mix_preferred(), DEFAULT_TOPIC, delivery_cfg(), DELIVERY_TIMEOUT, err_json(), failed_node_started_records_error_and_moves_on(), failure_waits_then_retries_and_lost_node_restarts(), idle_until_begin_then_walks_to_ready() (+34 more)

### Community 4 - "Snapshot Transfer"
Cohesion: 0.08
Nodes (50): sha256(), deserialize(), a_big_day_is_cut_at_the_cap_keeping_the_board_and_the_newest(), a_forged_event_in_a_consistent_bundle_is_rejected_by_the_replica(), a_max_size_snapshot_is_16_parts_and_one_byte_more_is_refused(), a_snapshot_is_one_day_of_one_board_newest_first_and_deterministic(), a_tampered_part_or_a_lying_manifest_is_refused(), a_tampered_snapshot_or_a_wrong_pointer_is_refused() (+42 more)

### Community 5 - "Replica Sync Rules"
Cohesion: 0.09
Nodes (29): adoption_rechecks_pow_against_the_board(), bad_signature_and_garbage_are_rejected(), board(), Caps, caps_are_enforced(), dedupes_by_id(), floor(), future_event_waits_until_the_clock_catches_up() (+21 more)

### Community 6 - "Account Keys"
Cohesion: 0.09
Nodes (35): Account, accounts_are_isolated(), acct(), alias_key(), alias_key_is_separate_normalised_and_scoped(), anonymous_keys_always_differ(), B1, B2 (+27 more)

### Community 7 - "Alias and Event Model"
Cohesion: 0.09
Nodes (39): alias(), alias_without_uid_carries_no_uid_bytes(), any_flipped_byte_is_rejected(), clean_alias(), DOMAIN, Event, every_body_kind_roundtrips(), every_who_mode_roundtrips_on_thread_and_reply() (+31 more)

### Community 9 - "Core JS Bindings"
Cohesion: 0.09
Nodes (41): accountCreate(), accountRotate(), accountsList(), backupExport(), backupImport(), boardCreate(), boardsList(), boardView() (+33 more)

### Community 11 - "Hybrid Logical Clock"
Cohesion: 0.11
Nodes (22): CTR_BITS, Hlc, monotonic_when_clock_stalls_or_goes_back(), observe_pulls_ahead_of_remote(), a_removed_event_stays_gone_after_a_rewrite_and_reload(), a_torn_tail_is_cut_at_every_possible_length_and_appends_continue(), Dir, events() (+14 more)

### Community 12 - "Forum Node Network"
Cohesion: 0.12
Nodes (4): backoff(), Forum, rand(), Wirelink

### Community 13 - "Network Admission Limits"
Cohesion: 0.09
Nodes (31): a_flood_of_fake_refs_cannot_push_out_verified_ones_and_one_board_gets_few_slots(), admit(), Bad, CATCHUP_AFTER_MS, CATCHUP_MARGIN_MS, GIVE_UP_CHECK, GIVE_UP_IMPORT, is_anon() (+23 more)

### Community 14 - "Project Agent Rules"
Cohesion: 0.06
Nodes (21): CLAUDE.md (project instructions), Agent roles (worker, fixer, architecture, graph update, research), CairnCorePlugin CMake project (Rust-backed Logos module), Catalog install chain, Basecamp (LogosBasecamp), cairn_core, cairn_ui, delivery_module (+13 more)

### Community 15 - "Unread Tracking"
Cohesion: 0.08
Nodes (23): Thread, a_saved_file_round_trips_and_garbage_is_empty(), marks_only_move_forward_and_the_maps_are_bounded(), MAX_BOARDS, MAX_THREADS, post(), ReadState, thread() (+15 more)

### Community 16 - "Anonymous Budget and Rate"
Cohesion: 0.05
Nodes (32): ACTIVE_MS, ANON_JITTER_MS, ANSWER_BYTES_PER_MIN, ANSWER_EVERY_MS, ANSWER_WAIT_MS, BOARD_PER_MIN, BOARDS_MAX, CEILING_PER_10MIN (+24 more)

### Community 17 - "Search Index"
Cohesion: 0.11
Nodes (24): a_board_limits_the_results_and_there_are_at_most_fifty(), clip(), Doc, edit_retract_and_hide_replace_or_remove_entries(), Hit, id(), ids(), Index (+16 more)

### Community 18 - "Reducer Authorship Keys"
Cohesion: 0.17
Nodes (23): Key, a_reply_claiming_another_board_than_its_thread_is_not_placed(), Author, Alias, Anonymous, Uid, BoardView, edit_only_by_the_author_and_last_edit_wins() (+15 more)

### Community 19 - "Backup Crypto"
Cohesion: 0.11
Nodes (23): accts(), cipher(), export(), import(), MAX_ACCOUNTS, MIN_PASSWORD, NONCE, NOT_BACKUP (+15 more)

### Community 20 - "Blob Store Jobs"
Cohesion: 0.07
Nodes (23): a_job_without_a_data_dir_ends_in_error_not_a_hang(), CACHE_AGE, CHUNK, DIR, DOWNLOAD, GRACE, LOCAL, MAX_BLOB (+15 more)

### Community 21 - "Display Formatting JS"
Cohesion: 0.09
Nodes (21): age(), ago(), backupError(), clip(), countText(), errorText(), esc(), failLine() (+13 more)

### Community 22 - "Module Build Metadata"
Cohesion: 0.07
Nodes (26): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, codegen, rust, dependencies (+18 more)

### Community 23 - "Sync Protocol"
Cohesion: 0.15
Nodes (19): ask_for_days_the_peer_has_and_we_differ_on(), board_topic(), classify_send_error(), day(), DAY_MS, days_to_ask(), digest(), digest_counts_per_day_and_ignores_old_days() (+11 more)

### Community 24 - "Late Joiner Scenarios"
Cohesion: 0.28
Nodes (23): a_bogus_ref_does_not_silence_a_node_that_holds_the_day(), a_history_node_fetches_every_snapshot_and_announces_nothing_extra(), a_late_node_catches_up_from_the_store_then_follows_live_and_replies_come_back(), a_missing_holder_is_retried_with_backoff_until_one_is_online(), a_post_made_offline_waits_in_the_outbox_then_goes_out_with_the_same_id(), a_post_whose_send_events_are_lost_turns_sent_when_it_comes_back(), a_snapshot_is_published_once_and_a_node_with_no_history_recovers_from_it_alone(), a_tampered_blob_imports_nothing_and_is_not_retried() (+15 more)

### Community 25 - "Test Bus and Fakes"
Cohesion: 0.13
Nodes (6): Bus, events_sent(), Fake, join(), Node, refs_sent()

### Community 26 - "UI Build Metadata"
Cohesion: 0.09
Nodes (21): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, dependencies, description, display_name (+13 more)

### Community 27 - "Proof of Work"
Cohesion: 0.18
Nodes (17): ANON_BITS, anonymous_floor_is_enforced(), anonymous_pays_more_than_identified_and_alias(), BOARD_CREATE_BITS, calibrate(), difficulty(), EDIT_BITS, hide() (+9 more)

### Community 28 - "Blob Transfer Retries"
Cohesion: 0.15
Nodes (15): a_first_stall_is_retried_for_uploads_and_downloads(), a_part_that_stalls_is_retried_and_one_that_never_comes_gives_up_and_resumes_later(), Get, fetch(), hex(), Mem, Parts, parts_round_trip_with_pauses_between_uploads_and_progress() (+7 more)

### Community 29 - "Publish Budget"
Cohesion: 0.22
Nodes (6): Budget, Counters, jitter(), Sched, Window, window_slides()

### Community 30 - "Snapshot E2E Script"
Cohesion: 0.23
Nodes (13): call(), cleanup(), ctl(), down(), has_board(), has_thread(), ready(), recover() (+5 more)

### Community 31 - "Holder Dial and Fetch"
Cohesion: 0.24
Nodes (9): CALL, dial_holder(), Events, PluginProxy, raw(), spawn_job(), value_of(), wait_or_cancel() (+1 more)

### Community 32 - "Token Bucket"
Cohesion: 0.22
Nodes (5): Bucket, fifty_nodes_and_a_thousand_posts_stay_inside_the_budget(), forged_requests_never_take_room_from_own_posts(), Intake, one_snapshot_per_board_and_day_and_twelve_an_hour()

### Community 33 - "Convergence Tests"
Cohesion: 0.29
Nodes (10): a_replica_merged_from_two_halves_equals_one_fed_everything(), any_delivery_order_with_duplicates_gives_the_same_state(), delivery(), feed(), floor(), history(), mined(), NOW (+2 more)

### Community 34 - "Manifest Check Script"
Cohesion: 0.23
Nodes (6): annotate(), emit(), fmt(), main(), read_manifest(), summary()

### Community 35 - "Forum E2E Script"
Cohesion: 0.27
Nodes (12): call(), ctl(), down(), has_board(), has_reply(), has_thread(), outbox_state(), ready() (+4 more)

### Community 36 - "Decode Errors"
Cohesion: 0.15
Nodes (13): decode(), DecodeError, BadDomain, BadKey, BadShape, BadSig, BadVersion, BodyTooLong (+5 more)

### Community 37 - "Returning User Script"
Cohesion: 0.30
Nodes (12): call(), ctl(), down(), has_board(), has_reply(), has_thread(), outbox_state(), ready() (+4 more)

### Community 38 - "Blob Download and Keep"
Cohesion: 0.29
Nodes (4): Blobs, get_test(), JOB_SEQ, note_bring_up()

### Community 39 - "Board Command Bodies"
Cohesion: 0.17
Nodes (12): Body, BoardCreate, Edit, Link, ModHide, Reply, Retract, Who (+4 more)

### Community 40 - "Client Bring-up"
Cohesion: 0.19
Nodes (10): T, base(), Client, config_gets_own_data_dir_and_env_wins(), keep_file(), node_config(), retry(), size_is_bounded_before_any_call_and_status_answers_without_storage() (+2 more)

### Community 41 - "Digest Timing"
Cohesion: 0.17
Nodes (8): answers_are_capped_by_count_rate_and_bytes(), bucket_refills_with_the_injected_clock(), digest_is_due_at_open_then_every_period_and_faster_when_active(), have_once_per_bucket_day_per_minute(), intake_charges_the_global_bucket_only_for_messages_it_lets_through(), matching_peer_digest_suppresses_ours_for_one_period_only(), posts_burst_three_then_one_per_five_seconds_then_twenty_per_ten_minutes(), publish_ceiling_binds_own_traffic_and_store_queries_do_not_count()

### Community 42 - "Blob Progress Events"
Cohesion: 0.18
Nodes (9): Done, Put, JOBS, PROGRESS, SERIAL, STATUS, submit(), submit_put() (+1 more)

### Community 43 - "Message Pump"
Cohesion: 0.18
Nodes (3): Msg, pump(), tick()

### Community 45 - "Storage Two-Node Script"
Cohesion: 0.50
Nodes (8): call(), ctl(), down(), fail(), holder(), job(), storage-two-node.sh script, up()

### Community 46 - "Late Joiner Script"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), late-joiner.sh script, up()

### Community 47 - "Two-Node Script"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), two-node.sh script, up()

### Community 48 - "Receive Memory Caps"
Cohesion: 0.33
Nodes (5): Drop, Board, Global, receive_caps_drop_and_count_per_key_board_and_global(), receive_memory_is_bounded()

### Community 49 - "Repin Check Script"
Cohesion: 0.50
Nodes (3): lib-host.sh script, repin-check.sh script, step()

### Community 50 - "Real Run Script"
Cohesion: 0.60
Nodes (3): launch(), real-run.sh script, shot()

### Community 51 - "History Node Script"
Cohesion: 1.00
Nodes (3): call(), ctl(), history-node.sh script

### Community 54 - "Core Crates"
Cohesion: 0.67
Nodes (3): cairn_core, cairn_logic, cairn_logic-fuzz

## Ambiguous Edges - Review These
- `ui/icons/cairn.png (app icon, flat slate-blue square)` → `Royal minimalism UI direction`  [AMBIGUOUS]
  CLAUDE.md · relation: conceptually_related_to

## Knowledge Gaps
- **287 isolated node(s):** `Node key not set risk`, `Still manual items`, `Build the packages`, `lgpm package manager`, `Install check without the GUI (lgpm)` (+282 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 496 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **24 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **What is the exact relationship between `ui/icons/cairn.png (app icon, flat slate-blue square)` and `Royal minimalism UI direction`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `CairnCoreModule` connect `Core Module Accounts API` to `Cairn Module Facade`, `Module Panic Safety`, `Module Context Hooks`?**
  _High betweenness centrality (0.069) - this node is a cross-community bridge._
- **Are the 32 inferred relationships involving `new_key()` (e.g. with `link_rejects_forgery()` and `one_time_key()`) actually correct?**
  _`new_key()` has 32 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Node key not set risk`, `Still manual items`, `Build the packages` to the rest of the system?**
  _287 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Forum Board View` be split into smaller, more focused modules?**
  _Cohesion score 0.05356081826670062 - nodes in this community are weakly interconnected._
- **Why does `Cairn` connect `Cairn Module Facade` to `Forum Board View`, `Core Module Accounts API`, `Module Panic Safety`, `Module Context Hooks`, `Test Bus and Fakes`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Should `Outbox Retry Queue` be split into smaller, more focused modules?**
  _Cohesion score 0.055412371134020616 - nodes in this community are weakly interconnected._
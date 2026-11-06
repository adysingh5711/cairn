# Graph Report - forum-app-logos  (2026-11-07)

## Corpus Check
- 54 files · ~72,124 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 82 file(s) not represented in the graph (top: .qml 65, (none) 13, .lock 2)

## Summary
- 1435 nodes · 3421 edges · 67 communities (49 shown, 18 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 146 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Community 0
- Community 1
- Community 2
- Community 3
- Community 4
- Community 5
- Community 6
- Community 7
- Community 8
- Community 9
- Community 10
- Community 11
- Community 12
- Community 13
- Community 14
- Community 15
- Community 16
- Community 17
- Community 18
- Community 19
- Community 20
- Community 21
- Community 22
- Community 23
- Community 24
- Community 25
- Community 26
- Community 27
- Community 28
- Community 29
- Community 30
- Community 31
- Community 32
- Community 33
- Community 34
- Community 35
- Community 36
- Community 37
- Community 38
- Community 39
- Community 40
- Community 41
- Community 42
- Community 43
- Community 44
- Community 45
- Community 46
- Community 47
- Community 48
- Community 49
- Community 50
- Community 51
- Community 53
- Community 54
- Community 55
- Community 56
- Community 57
- Community 58
- Community 59
- Community 60
- Community 64

## God Nodes (most connected - your core abstractions)
1. `Forum` - 62 edges
2. `Cairn` - 47 edges
3. `new_key()` - 45 edges
4. `CairnCoreModule` - 39 edges
5. `guard()` - 39 edges
6. `j()` - 37 edges
7. `sign()` - 36 edges
8. `call()` - 35 edges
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

## Communities (67 total, 18 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.06
Nodes (58): a_draft_id_makes_one_post_and_clears_the_draft(), a_sent_entry_cannot_be_discarded_and_keeps_its_post(), a_stopped_mining_entry_is_mined_again_after_restart(), acct_id(), acct_json(), ALL, an_old_or_unknown_rev_lists_everything_and_the_ring_is_bounded(), anonymous_posts_use_different_keys_and_none_is_the_uid_key() (+50 more)

### Community 1 - "Community 1"
Cohesion: 0.06
Nodes (58): a_discarded_entry_stays_gone_after_a_restart(), a_refused_entry_does_not_block_the_next_but_a_retry_does(), BACKOFF_MS, backoff_schedule_jitter_and_user_retry_after_six(), bad_record_and_unreadable_dir(), caps(), COMPACT_MIN, crash_mid_send_resends_once_not_twice() (+50 more)

### Community 2 - "Community 2"
Cohesion: 0.06
Nodes (53): accts(), cipher(), export(), import(), MAX_ACCOUNTS, MIN_PASSWORD, NONCE, NOT_BACKUP (+45 more)

### Community 3 - "Community 3"
Cohesion: 0.06
Nodes (24): create(), delivered(), delivered_once(), info(), listen(), LISTENING, Live, now_ms() (+16 more)

### Community 4 - "Community 4"
Cohesion: 0.08
Nodes (50): sha256(), deserialize(), a_big_day_is_cut_at_the_cap_keeping_the_board_and_the_newest(), a_forged_event_in_a_consistent_bundle_is_rejected_by_the_replica(), a_max_size_snapshot_is_16_parts_and_one_byte_more_is_refused(), a_snapshot_is_one_day_of_one_board_newest_first_and_deterministic(), a_tampered_part_or_a_lying_manifest_is_refused(), a_tampered_snapshot_or_a_wrong_pointer_is_refused() (+42 more)

### Community 5 - "Community 5"
Cohesion: 0.09
Nodes (28): adoption_rechecks_pow_against_the_board(), bad_signature_and_garbage_are_rejected(), board(), Caps, caps_are_enforced(), dedupes_by_id(), future_event_waits_until_the_clock_catches_up(), FUTURE_MS (+20 more)

### Community 6 - "Community 6"
Cohesion: 0.10
Nodes (38): alias(), alias_without_uid_carries_no_uid_bytes(), any_flipped_byte_is_rejected(), decode(), DOMAIN, Event, every_body_kind_roundtrips(), every_who_mode_roundtrips_on_thread_and_reply() (+30 more)

### Community 7 - "Community 7"
Cohesion: 0.11
Nodes (22): CTR_BITS, Hlc, monotonic_when_clock_stalls_or_goes_back(), observe_pulls_ahead_of_remote(), a_removed_event_stays_gone_after_a_rewrite_and_reload(), a_torn_tail_is_cut_at_every_possible_length_and_appends_continue(), Dir, events() (+14 more)

### Community 8 - "Community 8"
Cohesion: 0.06
Nodes (21): CLAUDE.md (project instructions), Agent roles (worker, fixer, architecture, graph update, research), CairnCorePlugin CMake project (Rust-backed Logos module), Catalog install chain, Basecamp (LogosBasecamp), cairn_core, cairn_ui, delivery_module (+13 more)

### Community 9 - "Community 9"
Cohesion: 0.05
Nodes (32): ACTIVE_MS, ANON_JITTER_MS, ANSWER_BYTES_PER_MIN, ANSWER_EVERY_MS, ANSWER_WAIT_MS, BOARD_PER_MIN, BOARDS_MAX, CEILING_PER_10MIN (+24 more)

### Community 11 - "Community 11"
Cohesion: 0.13
Nodes (6): backoff(), Forum, pump(), rand(), tick(), Wirelink

### Community 12 - "Community 12"
Cohesion: 0.11
Nodes (35): accountCreate(), accountRotate(), accountsList(), backupExport(), backupImport(), boardCreate(), boardsList(), boardView() (+27 more)

### Community 14 - "Community 14"
Cohesion: 0.07
Nodes (25): a_job_without_a_data_dir_ends_in_error_not_a_hang(), CACHE_AGE, CHUNK, DIR, DOWNLOAD, GRACE, LOCAL, MAX_BLOB (+17 more)

### Community 15 - "Community 15"
Cohesion: 0.23
Nodes (24): a_bogus_ref_does_not_silence_a_node_that_holds_the_day(), a_history_node_fetches_every_snapshot_and_announces_nothing_extra(), a_late_node_catches_up_from_the_store_then_follows_live_and_replies_come_back(), a_missing_holder_is_retried_with_backoff_until_one_is_online(), a_post_made_offline_waits_in_the_outbox_then_goes_out_with_the_same_id(), a_post_whose_send_events_are_lost_turns_sent_when_it_comes_back(), a_snapshot_is_published_once_and_a_node_with_no_history_recovers_from_it_alone(), a_tampered_blob_imports_nothing_and_is_not_retried() (+16 more)

### Community 16 - "Community 16"
Cohesion: 0.21
Nodes (16): a_reply_claiming_another_board_than_its_thread_is_not_placed(), BoardView, edit_only_by_the_author_and_last_edit_wins(), Forum, mod_hide_only_by_board_mods_and_only_inside_their_board(), muting_a_key_blanks_its_posts_and_works_for_anonymous_ones(), orphan_reply_is_adopted_when_its_thread_arrives(), Post (+8 more)

### Community 17 - "Community 17"
Cohesion: 0.07
Nodes (26): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, codegen, rust, dependencies (+18 more)

### Community 18 - "Community 18"
Cohesion: 0.15
Nodes (19): ask_for_days_the_peer_has_and_we_differ_on(), board_topic(), classify_send_error(), day(), DAY_MS, days_to_ask(), digest(), digest_counts_per_day_and_ignores_old_days() (+11 more)

### Community 19 - "Community 19"
Cohesion: 0.11
Nodes (16): age(), ago(), backupError(), clip(), errorText(), failLine(), inFlight(), outboxState() (+8 more)

### Community 20 - "Community 20"
Cohesion: 0.10
Nodes (18): Bad, CATCHUP_AFTER_MS, CATCHUP_MARGIN_MS, GIVE_UP_CHECK, GIVE_UP_IMPORT, is_anon(), LAST_SEEN, MAX_PENDING (+10 more)

### Community 21 - "Community 21"
Cohesion: 0.16
Nodes (18): ANON_BITS, anonymous_floor_is_enforced(), anonymous_pays_more_than_identified_and_alias(), BOARD_CREATE_BITS, calibrate(), difficulty(), EDIT_BITS, hide() (+10 more)

### Community 22 - "Community 22"
Cohesion: 0.18
Nodes (13): a_first_stall_is_retried_for_uploads_and_downloads(), a_part_that_stalls_is_retried_and_one_that_never_comes_gives_up_and_resumes_later(), fetch(), Mem, Parts, parts_round_trip_with_pauses_between_uploads_and_progress(), pointer_for(), publish() (+5 more)

### Community 23 - "Community 23"
Cohesion: 0.09
Nodes (21): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, dependencies, description, display_name (+13 more)

### Community 24 - "Community 24"
Cohesion: 0.11
Nodes (19): Key, Body, BoardCreate, Edit, Link, ModHide, Reply, Retract (+11 more)

### Community 25 - "Community 25"
Cohesion: 0.14
Nodes (12): b64(), Page, page_decodes_payload_and_marks_source(), PAGE_MAX, PAGES_MAX, parse_page(), QUERY_TIMEOUT_MS, request() (+4 more)

### Community 26 - "Community 26"
Cohesion: 0.22
Nodes (6): Budget, Counters, jitter(), one_snapshot_per_board_and_day_and_twelve_an_hour(), Sched, Window

### Community 27 - "Community 27"
Cohesion: 0.19
Nodes (14): a_flood_of_fake_refs_cannot_push_out_verified_ones_and_one_board_gets_few_slots(), admit(), join(), load_refs(), rank(), refs_survive_a_restart_with_status_and_failures(), RefState, RefStatus (+6 more)

### Community 28 - "Community 28"
Cohesion: 0.19
Nodes (14): base(), CALL, Client, config_gets_own_data_dir_and_env_wins(), Events, get_test(), node_config(), PluginProxy (+6 more)

### Community 29 - "Community 29"
Cohesion: 0.25
Nodes (12): Local, View, a_replica_merged_from_two_halves_equals_one_fed_everything(), any_delivery_order_with_duplicates_gives_the_same_state(), delivery(), feed(), floor(), history() (+4 more)

### Community 30 - "Community 30"
Cohesion: 0.23
Nodes (13): call(), cleanup(), ctl(), down(), has_board(), has_thread(), ready(), recover() (+5 more)

### Community 31 - "Community 31"
Cohesion: 0.15
Nodes (12): MAX_DAYS, MAX_HAVE, MAX_WIRE, oversize_and_trailing_and_long_lists_are_rejected(), Wire, Event, Have, SnapshotRef (+4 more)

### Community 32 - "Community 32"
Cohesion: 0.13
Nodes (14): config_is_plain_delivery_with_mix_preferred(), DEFAULT_TOPIC, delivery_cfg(), DELIVERY_TIMEOUT, INBOX_MAX, MAX_PAYLOAD, NET_MAX, OUTCOMES_MAX (+6 more)

### Community 33 - "Community 33"
Cohesion: 0.15
Nodes (4): Bus, events_sent(), Fake, refs_sent()

### Community 34 - "Community 34"
Cohesion: 0.27
Nodes (4): Blobs, hex(), JOB_SEQ, note_bring_up()

### Community 35 - "Community 35"
Cohesion: 0.24
Nodes (4): Bucket, fifty_nodes_and_a_thousand_posts_stay_inside_the_budget(), forged_requests_never_take_room_from_own_posts(), Intake

### Community 36 - "Community 36"
Cohesion: 0.15
Nodes (8): err_json(), Stage, Created, Down, Ready, Started, Starting, State

### Community 37 - "Community 37"
Cohesion: 0.27
Nodes (12): call(), ctl(), down(), has_board(), has_reply(), has_thread(), outbox_state(), ready() (+4 more)

### Community 38 - "Community 38"
Cohesion: 0.14
Nodes (10): answers_are_capped_by_count_rate_and_bytes(), bucket_refills_with_the_injected_clock(), digest_is_due_at_open_then_every_period_and_faster_when_active(), have_once_per_bucket_day_per_minute(), intake_charges_the_global_bucket_only_for_messages_it_lets_through(), matching_peer_digest_suppresses_ours_for_one_period_only(), posts_burst_three_then_one_per_five_seconds_then_twenty_per_ten_minutes(), publish_ceiling_binds_own_traffic_and_store_queries_do_not_count() (+2 more)

### Community 39 - "Community 39"
Cohesion: 0.16
Nodes (7): inbox_filters_topic_dedupes_and_drains(), send_events_route_by_id_never_go_back_and_report_once(), SendState, Error, Propagated, Queued, Sent

### Community 40 - "Community 40"
Cohesion: 0.18
Nodes (11): Done, Get, Put, JOBS, PROGRESS, SERIAL, STATUS, submit() (+3 more)

### Community 41 - "Community 41"
Cohesion: 0.18
Nodes (11): DecodeError, BadDomain, BadKey, BadShape, BadSig, BadVersion, BodyTooLong, FieldTooLong (+3 more)

### Community 42 - "Community 42"
Cohesion: 0.38
Nodes (7): failed_node_started_records_error_and_moves_on(), failure_waits_then_retries_and_lost_node_restarts(), idle_until_begin_then_walks_to_ready(), node_started_mid_start_is_not_overwritten_and_starting_times_out(), preset_changes_only_while_down(), ready(), send_checks()

### Community 45 - "Community 45"
Cohesion: 0.29
Nodes (5): lost_node(), Step, Create, Start, Subscribe

### Community 46 - "Community 46"
Cohesion: 0.54
Nodes (7): call(), ctl(), down(), fail(), job(), storage-two-node.sh script, up()

### Community 47 - "Community 47"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), late-joiner.sh script, up()

### Community 48 - "Community 48"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), two-node.sh script, up()

### Community 49 - "Community 49"
Cohesion: 0.33
Nodes (5): Drop, Board, Global, receive_caps_drop_and_count_per_key_board_and_global(), receive_memory_is_bounded()

### Community 50 - "Community 50"
Cohesion: 0.60
Nodes (3): launch(), real-run.sh script, shot()

### Community 51 - "Community 51"
Cohesion: 1.00
Nodes (3): call(), ctl(), history-node.sh script

### Community 54 - "Community 54"
Cohesion: 0.67
Nodes (3): cairn_core, cairn_logic, cairn_logic-fuzz

## Ambiguous Edges - Review These
- `ui/icons/cairn.png (app icon, flat slate-blue square)` → `Royal minimalism UI direction`  [AMBIGUOUS]
  CLAUDE.md · relation: conceptually_related_to

## Knowledge Gaps
- **274 isolated node(s):** `category`, `extra_include_dirs`, `extra_link_libraries`, `extra_sources`, `find_packages` (+269 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 453 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **What is the exact relationship between `ui/icons/cairn.png (app icon, flat slate-blue square)` and `Royal minimalism UI direction`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `Outbox` connect `Community 1` to `Community 0`, `Community 20`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._
- **Are the 32 inferred relationships involving `new_key()` (e.g. with `link_rejects_forgery()` and `one_time_key()`) actually correct?**
  _`new_key()` has 32 INFERRED edges - model-reasoned connections that need verification._
- **What connects `category`, `extra_include_dirs`, `extra_link_libraries` to the rest of the system?**
  _274 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.05974253218347707 - nodes in this community are weakly interconnected._
- **Why does `Forum` connect `Community 0` to `Community 1`, `Community 2`, `Community 5`, `Community 7`, `Community 20`, `Community 29`?**
  _High betweenness centrality (0.032) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.055412371134020616 - nodes in this community are weakly interconnected._
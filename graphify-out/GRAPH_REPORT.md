# Graph Report - forum-app-logos  (2026-11-06)

## Corpus Check
- 63 files · ~156,531 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 76 file(s) not represented in the graph (top: .qml 60, (none) 12, .lock 2)

## Summary
- 1085 nodes · 2426 edges · 36 communities (27 shown, 9 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 102 edges (avg confidence: 0.85)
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
- Community 30
- Community 31
- Community 32
- Community 33
- Community 34

## God Nodes (most connected - your core abstractions)
1. `Forum` - 54 edges
2. `new_key()` - 41 edges
3. `Cairn` - 37 edges
4. `sign()` - 34 edges
5. `Outbox` - 32 edges
6. `Replica` - 30 edges
7. `CairnCoreModule` - 30 edges
8. `call()` - 29 edges
9. `j()` - 25 edges
10. `Account` - 24 edges

## Surprising Connections (you probably didn't know these)
- `Royal minimalism UI direction` --conceptually_related_to--> `ui/icons/cairn.png (app icon, flat slate-blue square)`  [AMBIGUOUS]
  CLAUDE.md → ui/icons/cairn.png
- `Release all modules workflow issue` --conceptually_related_to--> `CI workflow (ci.yml)`  [AMBIGUOUS]
  docs/catalog.md → .github/workflows/ci.yml
- `Decisions already made by the user` --references--> `D4 IP privacy: mix routing Preferred plus send jitter`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `Decisions already made by the user` --references--> `D7 Catalog install chain: no known issue, verify in M0`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `Decisions already made by the user` --references--> `D5 Testnet 0.4: build on Delivery 0.3.3 pins, re-pin last`  [INFERRED]
  CLAUDE.md → docs/decisions.md

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **logos.dev network decision and its M0 evidence** — claude_user_decisions, docs_decisions_d2_network, docs_m0_findings_delivery_module [INFERRED 0.85]
- **Cairn decision log entries D1 to D7** — docs_decisions_d1_name, docs_decisions_d2_network, docs_decisions_d3_late_joiners, docs_decisions_d4_ip_privacy, docs_decisions_d5_testnet_04, docs_decisions_d6_ui_path, docs_decisions_d7_catalog_install [EXTRACTED 1.00]

## Communities (36 total, 9 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.06
Nodes (58): a_draft_id_makes_one_post_and_clears_the_draft(), a_stopped_mining_entry_is_mined_again_after_restart(), acct_id(), acct_json(), ALL, an_old_or_unknown_rev_lists_everything_and_the_ring_is_bounded(), anonymous_posts_use_different_keys_and_none_is_the_uid_key(), backup_roundtrip_into_a_fresh_data_dir() (+50 more)

### Community 1 - "Community 1"
Cohesion: 0.05
Nodes (56): a_refused_entry_does_not_block_the_next_but_a_retry_does(), BACKOFF_MS, backoff_schedule_jitter_and_user_retry_after_six(), bad_record_and_unreadable_dir(), caps(), COMPACT_MIN, crash_mid_send_resends_once_not_twice(), deserialize() (+48 more)

### Community 2 - "Community 2"
Cohesion: 0.06
Nodes (53): accts(), cipher(), export(), import(), MAX_ACCOUNTS, MIN_PASSWORD, NONCE, NOT_BACKUP (+45 more)

### Community 3 - "Community 3"
Cohesion: 0.05
Nodes (44): ACTIVE_MS, ANON_JITTER_MS, ANSWER_BYTES_PER_MIN, ANSWER_EVERY_MS, answers_are_capped_by_count_rate_and_bytes(), BOARD_PER_MIN, BOARDS_MAX, Bucket (+36 more)

### Community 4 - "Community 4"
Cohesion: 0.05
Nodes (42): config_is_plain_delivery_with_mix_preferred(), DEFAULT_TOPIC, delivery_cfg(), DELIVERY_TIMEOUT, err_json(), failed_node_started_records_error_and_moves_on(), failure_waits_then_retries_and_lost_node_restarts(), idle_until_begin_then_walks_to_ready() (+34 more)

### Community 5 - "Community 5"
Cohesion: 0.07
Nodes (21): Msg, Bad, Bus, CATCHUP_AFTER_MS, CATCHUP_MARGIN_MS, Fake, Forum, hex_id() (+13 more)

### Community 6 - "Community 6"
Cohesion: 0.06
Nodes (31): b64(), Page, page_decodes_payload_and_marks_source(), PAGE_MAX, PAGES_MAX, parse_page(), QUERY_TIMEOUT_MS, request() (+23 more)

### Community 7 - "Community 7"
Cohesion: 0.09
Nodes (28): adoption_rechecks_pow_against_the_board(), bad_signature_and_garbage_are_rejected(), board(), Caps, caps_are_enforced(), dedupes_by_id(), future_event_waits_until_the_clock_catches_up(), FUTURE_MS (+20 more)

### Community 8 - "Community 8"
Cohesion: 0.10
Nodes (36): alias(), alias_without_uid_carries_no_uid_bytes(), any_flipped_byte_is_rejected(), DOMAIN, every_body_kind_roundtrips(), every_who_mode_roundtrips_on_thread_and_reply(), MAX_ALIAS, MAX_BOARD_NAME (+28 more)

### Community 9 - "Community 9"
Cohesion: 0.06
Nodes (21): CLAUDE.md (project instructions), Agent roles (worker, fixer, architecture, graph update, research), CairnCorePlugin CMake project (Rust-backed Logos module), Catalog install chain, Basecamp (LogosBasecamp), cairn_core, cairn_ui, delivery_module (+13 more)

### Community 10 - "Community 10"
Cohesion: 0.10
Nodes (21): CTR_BITS, Hlc, monotonic_when_clock_stalls_or_goes_back(), observe_pulls_ahead_of_remote(), ask_for_days_the_peer_has_and_we_differ_on(), board_topic(), classify_send_error(), day() (+13 more)

### Community 11 - "Community 11"
Cohesion: 0.19
Nodes (19): Key, a_reply_claiming_another_board_than_its_thread_is_not_placed(), BoardView, edit_only_by_the_author_and_last_edit_wins(), Forum, Local, mod_hide_only_by_board_mods_and_only_inside_their_board(), muting_a_key_blanks_its_posts_and_works_for_anonymous_ones() (+11 more)

### Community 12 - "Community 12"
Cohesion: 0.13
Nodes (29): accountCreate(), accountRotate(), accountsList(), backupExport(), backupImport(), boardCreate(), boardsList(), boardView() (+21 more)

### Community 13 - "Community 13"
Cohesion: 0.15
Nodes (16): a_torn_tail_is_cut_at_every_possible_length_and_appends_continue(), Dir, events(), garbage_length_and_a_corrupt_record_do_not_lose_what_is_whole(), load_local(), LOCAL, local_list_roundtrips_and_atomic_write_leaves_no_temp(), LOG (+8 more)

### Community 16 - "Community 16"
Cohesion: 0.08
Nodes (23): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, codegen, rust, dependencies (+15 more)

### Community 17 - "Community 17"
Cohesion: 0.09
Nodes (21): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, dependencies, description, display_name (+13 more)

### Community 18 - "Community 18"
Cohesion: 0.16
Nodes (16): ANON_BITS, anonymous_floor_is_enforced(), anonymous_pays_more_than_identified_and_alias(), BOARD_CREATE_BITS, calibrate(), difficulty(), EDIT_BITS, leading_zero_bits() (+8 more)

### Community 19 - "Community 19"
Cohesion: 0.14
Nodes (11): Build the packages, Release all modules workflow issue, CI workflow (ci.yml), build job (nix lgx-portable), logic job (cargo test), annotate(), emit(), fmt() (+3 more)

### Community 20 - "Community 20"
Cohesion: 0.12
Nodes (11): age(), ago(), backupError(), errorText(), failLine(), outboxState(), pendingInfo(), plainReason() (+3 more)

### Community 21 - "Community 21"
Cohesion: 0.13
Nodes (18): decode(), DecodeError, BadDomain, BadKey, BadShape, BadSig, BadVersion, BodyTooLong (+10 more)

### Community 22 - "Community 22"
Cohesion: 0.11
Nodes (18): Body, BoardCreate, Edit, Link, ModHide, Reply, Retract, Thread (+10 more)

### Community 23 - "Community 23"
Cohesion: 0.16
Nodes (12): MAX_DAYS, MAX_HAVE, MAX_WIRE, oversize_and_trailing_and_long_lists_are_rejected(), Wire, Event, Have, SnapshotRef (+4 more)

### Community 24 - "Community 24"
Cohesion: 0.29
Nodes (10): a_replica_merged_from_two_halves_equals_one_fed_everything(), any_delivery_order_with_duplicates_gives_the_same_state(), delivery(), feed(), floor(), history(), mined(), NOW (+2 more)

### Community 25 - "Community 25"
Cohesion: 0.27
Nodes (12): call(), ctl(), down(), has_board(), has_reply(), has_thread(), outbox_state(), ready() (+4 more)

### Community 27 - "Community 27"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), late-joiner.sh script, up()

### Community 28 - "Community 28"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), two-node.sh script, up()

### Community 30 - "Community 30"
Cohesion: 0.67
Nodes (3): cairn_core, cairn_logic, cairn_logic-fuzz

## Ambiguous Edges - Review These
- `CI workflow (ci.yml)` → `Release all modules workflow issue`  [AMBIGUOUS]
  docs/catalog.md · relation: conceptually_related_to
- `Royal minimalism UI direction` → `ui/icons/cairn.png (app icon, flat slate-blue square)`  [AMBIGUOUS]
  CLAUDE.md · relation: conceptually_related_to

## Knowledge Gaps
- **217 isolated node(s):** `name`, `display_name`, `version`, `type`, `interface` (+212 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 380 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **What is the exact relationship between `CI workflow (ci.yml)` and `Release all modules workflow issue`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `Cairn` connect `Community 15` to `Community 0`, `Community 5`, `Community 14`, `Community 26`, `Community 29`?**
  _High betweenness centrality (0.055) - this node is a cross-community bridge._
- **Are the 28 inferred relationships involving `new_key()` (e.g. with `link_rejects_forgery()` and `one_time_key()`) actually correct?**
  _`new_key()` has 28 INFERRED edges - model-reasoned connections that need verification._
- **What connects `name`, `display_name`, `version` to the rest of the system?**
  _217 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.05854341736694678 - nodes in this community are weakly interconnected._
- **What is the exact relationship between `Royal minimalism UI direction` and `ui/icons/cairn.png (app icon, flat slate-blue square)`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `Forum` connect `Community 0` to `Community 1`, `Community 2`, `Community 5`, `Community 7`, `Community 10`, `Community 11`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
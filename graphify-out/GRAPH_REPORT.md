# Graph Report - forum-app-logos  (2026-11-06)

## Corpus Check
- Corpus is ~24,037 words - fits in a single context window. You may not need a graph.

## Summary
- 649 nodes · 1286 edges · 24 communities (22 shown, 2 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 67 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Event and Alias Tests
- Budget and Anon Delay
- Logic Config and Topics
- Replica Sync and PoW
- Account Keys
- Board Core Types
- Project Agent Guidelines
- Atomic Flags and Fuzzing
- Hybrid Logical Clock
- Proof of Work
- Persistence Layer
- Crypto Dependencies
- Core Module Metadata
- UI Module Metadata
- Message Store
- CI and Release Workflows
- Wire Protocol
- Decode Errors
- Late-Joiner Scripts
- Two-Node Scripts
- Core JS Bridge
- Cairn Crates
- Lgpm Install Check
- Local Test Catalog

## God Nodes (most connected - your core abstractions)
1. `new_key()` - 38 edges
2. `sign()` - 31 edges
3. `Replica` - 28 edges
4. `Body` - 20 edges
5. `State` - 19 edges
6. `Budget` - 18 edges
7. `Account` - 18 edges
8. `Unsigned` - 15 edges
9. `DecodeError` - 14 edges
10. `board()` - 14 edges

## Surprising Connections (you probably didn't know these)
- `Royal minimalism UI direction` --conceptually_related_to--> `ui/icons/cairn.png (app icon, flat slate-blue square)`  [AMBIGUOUS]
  CLAUDE.md → ui/icons/cairn.png
- `Decisions already made by the user` --references--> `D4 IP privacy: mix routing Preferred plus send jitter`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `Decisions already made by the user` --references--> `D7 Catalog install chain: no known issue, verify in M0`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `Release all modules workflow issue` --conceptually_related_to--> `CI workflow (ci.yml)`  [AMBIGUOUS]
  docs/catalog.md → .github/workflows/ci.yml
- `Decisions already made by the user` --references--> `D5 Testnet 0.4: build on Delivery 0.3.3 pins, re-pin last`  [INFERRED]
  CLAUDE.md → docs/decisions.md

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Cairn decision log entries D1 to D7** — docs_decisions_d1_name, docs_decisions_d2_network, docs_decisions_d3_late_joiners, docs_decisions_d4_ip_privacy, docs_decisions_d5_testnet_04, docs_decisions_d6_ui_path, docs_decisions_d7_catalog_install [EXTRACTED 1.00]
- **logos.dev network decision and its M0 evidence** — claude_user_decisions, docs_decisions_d2_network, docs_m0_findings_delivery_module [INFERRED 0.85]

## Communities (24 total, 2 thin omitted)

### Community 0 - "Event and Alias Tests"
Cohesion: 0.07
Nodes (60): alias(), alias_without_uid_carries_no_uid_bytes(), any_flipped_byte_is_rejected(), Body, BoardCreate, Edit, Link, ModHide (+52 more)

### Community 1 - "Budget and Anon Delay"
Cohesion: 0.06
Nodes (40): ACTIVE_MS, ANON_JITTER_MS, ANSWER_BYTES_PER_MIN, ANSWER_EVERY_MS, answers_are_capped_by_count_rate_and_bytes(), BOARD_PER_MIN, BOARDS_MAX, Bucket (+32 more)

### Community 2 - "Logic Config and Topics"
Cohesion: 0.07
Nodes (39): config_is_plain_delivery_with_mix_preferred(), DEFAULT_TOPIC, delivery_cfg(), DELIVERY_TIMEOUT, failed_node_started_records_error_and_moves_on(), failure_waits_then_retries_and_lost_node_restarts(), idle_until_begin_then_walks_to_ready(), inbox_filters_topic_dedupes_and_drains() (+31 more)

### Community 3 - "Replica Sync and PoW"
Cohesion: 0.09
Nodes (28): adoption_rechecks_pow_against_the_board(), bad_signature_and_garbage_are_rejected(), board(), Caps, caps_are_enforced(), dedupes_by_id(), future_event_waits_until_the_clock_catches_up(), FUTURE_MS (+20 more)

### Community 4 - "Account Keys"
Cohesion: 0.09
Nodes (34): Account, accounts_are_isolated(), acct(), alias_key(), alias_key_is_separate_normalised_and_scoped(), anonymous_keys_always_differ(), B1, B2 (+26 more)

### Community 5 - "Board Core Types"
Cohesion: 0.13
Nodes (27): Drop, Board, Global, Key, a_reply_claiming_another_board_than_its_thread_is_not_placed(), Author, Alias, Anonymous (+19 more)

### Community 6 - "Project Agent Guidelines"
Cohesion: 0.06
Nodes (21): CLAUDE.md (project instructions), Agent roles (worker, fixer, architecture, graph update, research), CairnCorePlugin CMake project (Rust-backed Logos module), Catalog install chain, Basecamp (LogosBasecamp), cairn_core, cairn_ui, delivery_module (+13 more)

### Community 7 - "Atomic Flags and Fuzzing"
Cohesion: 0.12
Nodes (16): err_json(), T, create(), delivered(), delivered_once(), listen(), LISTENING, poll() (+8 more)

### Community 8 - "Hybrid Logical Clock"
Cohesion: 0.08
Nodes (7): CTR_BITS, Hlc, monotonic_when_clock_stalls_or_goes_back(), observe_pulls_ahead_of_remote(), Cairn, CairnCoreModule, glue_reports_link_down_and_refuses_sends_without_delivery()

### Community 9 - "Proof of Work"
Cohesion: 0.13
Nodes (19): ANON_BITS, anonymous_pays_more_than_identified_and_alias(), BOARD_CREATE_BITS, difficulty(), EDIT_BITS, leading_zero_bits(), leading_zeros(), POST_BITS (+11 more)

### Community 10 - "Persistence Layer"
Cohesion: 0.16
Nodes (16): a_torn_tail_is_cut_at_every_possible_length_and_appends_continue(), Dir, events(), garbage_length_and_a_corrupt_record_do_not_lose_what_is_whole(), load_local(), LOCAL, local_list_roundtrips_and_atomic_write_leaves_no_temp(), LOG (+8 more)

### Community 11 - "Crypto Dependencies"
Cohesion: 0.12
Nodes (17): accts(), cipher(), export(), import(), MAX_ACCOUNTS, MIN_PASSWORD, NONCE, NOT_BACKUP (+9 more)

### Community 12 - "Core Module Metadata"
Cohesion: 0.08
Nodes (23): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, codegen, rust, dependencies (+15 more)

### Community 13 - "UI Module Metadata"
Cohesion: 0.09
Nodes (21): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, dependencies, description, display_name (+13 more)

### Community 14 - "Message Store"
Cohesion: 0.14
Nodes (13): Msg, b64(), Page, page_decodes_payload_and_marks_source(), PAGE_MAX, PAGES_MAX, parse_page(), QUERY_TIMEOUT_MS (+5 more)

### Community 15 - "CI and Release Workflows"
Cohesion: 0.14
Nodes (11): Build the packages, Release all modules workflow issue, CI workflow (ci.yml), build job (nix lgx-portable), logic job (cargo test), annotate(), emit(), fmt() (+3 more)

### Community 16 - "Wire Protocol"
Cohesion: 0.15
Nodes (13): MAX_DAYS, MAX_HAVE, MAX_WIRE, oversize_and_trailing_and_long_lists_are_rejected(), Wire, Digest, Event, Have (+5 more)

### Community 17 - "Decode Errors"
Cohesion: 0.18
Nodes (11): DecodeError, BadDomain, BadKey, BadShape, BadSig, BadVersion, BodyTooLong, FieldTooLong (+3 more)

### Community 18 - "Late-Joiner Scripts"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), late-joiner.sh script, up()

### Community 19 - "Two-Node Scripts"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), two-node.sh script, up()

### Community 20 - "Core JS Bridge"
Cohesion: 0.83
Nodes (3): call(), decode(), send()

### Community 21 - "Cairn Crates"
Cohesion: 0.67
Nodes (3): cairn_core, cairn_logic, cairn_logic-fuzz

## Ambiguous Edges - Review These
- `Royal minimalism UI direction` → `ui/icons/cairn.png (app icon, flat slate-blue square)`  [AMBIGUOUS]
  CLAUDE.md · relation: conceptually_related_to
- `CI workflow (ci.yml)` → `Release all modules workflow issue`  [AMBIGUOUS]
  docs/catalog.md · relation: conceptually_related_to

## Knowledge Gaps
- **176 isolated node(s):** `name`, `display_name`, `version`, `type`, `interface` (+171 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 256 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **What is the exact relationship between `Royal minimalism UI direction` and `ui/icons/cairn.png (app icon, flat slate-blue square)`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `Replica` connect `Replica Sync and PoW` to `Persistence Layer`, `Board Core Types`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Are the 25 inferred relationships involving `new_key()` (e.g. with `link_rejects_forgery()` and `one_time_key()`) actually correct?**
  _`new_key()` has 25 INFERRED edges - model-reasoned connections that need verification._
- **What connects `name`, `display_name`, `version` to the rest of the system?**
  _176 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Event and Alias Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06965174129353234 - nodes in this community are weakly interconnected._
- **What is the exact relationship between `CI workflow (ci.yml)` and `Release all modules workflow issue`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `DecodeError` connect `Decode Errors` to `Event and Alias Tests`, `Replica Sync and PoW`?**
  _High betweenness centrality (0.028) - this node is a cross-community bridge._
# Graph Report - forum-app-logos  (2026-11-06)

## Corpus Check
- Corpus is ~5,438 words - fits in a single context window. You may not need a graph.

## Summary
- 195 nodes · 285 edges · 12 communities (11 shown, 1 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 14 edges (avg confidence: 0.86)
- Token cost: 9,000 input · 4,200 output

## Community Hubs (Navigation)
- Delivery Config Logic
- Atomic Link State
- Core CMake Metadata
- UI CMake Metadata
- Decisions and Project Setup
- Rust Core Bindings
- Node Lifecycle Stages
- Agent Workflow Rules
- Send State Machine
- Two-Node Test Script
- JS Core Client
- Crate Naming

## God Nodes (most connected - your core abstractions)
1. `State` - 19 edges
2. `Stage` - 9 edges
3. `ready()` - 9 edges
4. `SendState` - 8 edges
5. `CairnCoreModule` - 8 edges
6. `shared()` - 8 edges
7. `tick()` - 8 edges
8. `CLAUDE.md (project instructions)` - 8 edges
9. `Step` - 7 edges
10. `Cairn` - 7 edges

## Surprising Connections (you probably didn't know these)
- `Royal minimalism UI direction` --conceptually_related_to--> `ui/icons/cairn.png (app icon, flat slate-blue square)`  [AMBIGUOUS]
  CLAUDE.md → ui/icons/cairn.png
- `Ask user before RLN policy, paid, public, or success-criteria actions` --references--> `D2 Network: logos.dev with RLN off`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `Decisions already made by the user` --references--> `D4 IP privacy: mix routing Preferred plus send jitter`  [INFERRED]
  CLAUDE.md → docs/decisions.md
- `D1 Name: app Cairn, modules cairn_core and cairn_ui` --references--> `Cairn private forum on Logos (LP-0026)`  [INFERRED]
  docs/decisions.md → README.md
- `Decisions already made by the user` --references--> `D5 Testnet 0.4: build on Delivery 0.3.3 pins, re-pin last`  [INFERRED]
  CLAUDE.md → docs/decisions.md

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **logos.dev network decision and its M0 evidence** — claude_user_decisions, docs_decisions_d2_network, docs_m0_findings_delivery_module, docs_m0_findings_two_node_check [INFERRED 0.85]
- **M0 two-node message exchange pipeline** — docs_m0_findings_two_node_check, docs_m0_findings_delivery_module, docs_m0_findings_logoscore_host, core_cmakelists_cairncoreplugin, docs_m0_findings_portable_build_limit [INFERRED 0.85]
- **Cairn decision log entries D1 to D7** — docs_decisions_d1_name, docs_decisions_d2_network, docs_decisions_d3_late_joiners, docs_decisions_d4_ip_privacy, docs_decisions_d5_testnet_04, docs_decisions_d6_ui_path, docs_decisions_d7_catalog_install [EXTRACTED 1.00]

## Communities (12 total, 1 thin omitted)

### Community 0 - "Delivery Config Logic"
Cohesion: 0.09
Nodes (26): config_is_plain_delivery_with_mix_preferred(), DEFAULT_TOPIC, delivery_cfg(), DELIVERY_TIMEOUT, err_json(), failed_node_started_records_error_and_moves_on(), failure_waits_then_retries_and_lost_node_restarts(), idle_until_begin_then_walks_to_ready() (+18 more)

### Community 1 - "Atomic Link State"
Cohesion: 0.13
Nodes (12): create(), delivered(), delivered_once(), listen(), LISTENING, poll(), send(), send_test() (+4 more)

### Community 2 - "Core CMake Metadata"
Cohesion: 0.08
Nodes (23): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, codegen, rust, dependencies (+15 more)

### Community 3 - "UI CMake Metadata"
Cohesion: 0.09
Nodes (21): category, extra_include_dirs, extra_link_libraries, extra_sources, find_packages, dependencies, description, display_name (+13 more)

### Community 4 - "Decisions and Project Setup"
Cohesion: 0.15
Nodes (8): CairnCorePlugin CMake project (Rust-backed Logos module), docs/decisions.md (decision log), docs/m0-findings.md (M0 two-node findings), Delivery module 0.3.3 on logos.dev (Edge mode, anonymityLevel Preferred), logoscore dev-build host (darwin-arm64-dev), Two-node message exchange check (PASS), README.md (Cairn overview), Cairn private forum on Logos (LP-0026)

### Community 5 - "Rust Core Bindings"
Cohesion: 0.13
Nodes (3): Cairn, CairnCoreModule, glue_reports_link_down_and_refuses_sends_without_delivery()

### Community 6 - "Node Lifecycle Stages"
Cohesion: 0.15
Nodes (10): Stage, Created, Down, Ready, Started, Starting, Step, Create (+2 more)

### Community 7 - "Agent Workflow Rules"
Cohesion: 0.22
Nodes (3): CLAUDE.md (project instructions), Agent roles (worker, fixer, architecture, graph update, research), ui/icons/cairn.png (app icon, flat slate-blue square)

### Community 8 - "Send State Machine"
Cohesion: 0.33
Nodes (5): SendState, Error, Propagated, Queued, Sent

### Community 9 - "Two-Node Test Script"
Cohesion: 0.67
Nodes (6): call(), ctl(), down(), ready(), two-node.sh script, up()

### Community 10 - "JS Core Client"
Cohesion: 0.83
Nodes (3): call(), decode(), send()

## Ambiguous Edges - Review These
- `ui/icons/cairn.png (app icon, flat slate-blue square)` → `Royal minimalism UI direction`  [AMBIGUOUS]
  CLAUDE.md · relation: conceptually_related_to

## Knowledge Gaps
- **62 isolated node(s):** `name`, `display_name`, `version`, `type`, `interface` (+57 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 96 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **What is the exact relationship between `ui/icons/cairn.png (app icon, flat slate-blue square)` and `Royal minimalism UI direction`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._
- **Why does `State` connect `Delivery Config Logic` to `Send State Machine`, `Atomic Link State`, `Node Lifecycle Stages`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **What connects `name`, `display_name`, `version` to the rest of the system?**
  _62 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Delivery Config Logic` be split into smaller, more focused modules?**
  _Cohesion score 0.09487179487179487 - nodes in this community are weakly interconnected._
- **Why does `shared()` connect `Atomic Link State` to `Delivery Config Logic`?**
  _High betweenness centrality (0.038) - this node is a cross-community bridge._
- **Should `Atomic Link State` be split into smaller, more focused modules?**
  _Cohesion score 0.1339031339031339 - nodes in this community are weakly interconnected._
- **Should `Core CMake Metadata` be split into smaller, more focused modules?**
  _Cohesion score 0.08333333333333333 - nodes in this community are weakly interconnected._
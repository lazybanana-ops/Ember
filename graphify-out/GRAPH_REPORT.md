# Graph Report - ember  (2026-12-18)

## Corpus Check
- 30 files · ~26,455 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 1, .bgra 1, .xml 1)

## Summary
- 548 nodes · 1223 edges · 17 communities (13 shown, 4 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 56 edges (avg confidence: 0.76)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `fcdab66e`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- pages.rs
- render.rs
- hub.rs
- main.rs
- Ember product plan
- timer.rs
- ask.rs
- appearance.rs
- ember
- media.rs
- tasks.rs
- extras.rs
- services.rs
- AGENTS.md
- tray.rs

## God Nodes (most connected - your core abstractions)
1. `Surface` - 28 edges
2. `messages()` - 24 edges
3. `Cmd` - 21 edges
4. `Page` - 21 edges
5. `hit()` - 21 edges
6. `Action` - 20 edges
7. `get()` - 19 edges
8. `update()` - 19 edges
9. `read()` - 17 edges
10. `Look` - 16 edges

## Surprising Connections (you probably didn't know these)
- `paint()` --references--> `Look`  [INFERRED]
  src/render/pages.rs → src/appearance.rs
- `Transition` --references--> `Layout`  [INFERRED]
  src/render/transition.rs → src/main.rs
- `Action` --references--> `Cmd`  [INFERRED]
  src/main.rs → src/hub.rs
- `timer_preset_survives_relaunch_and_legacy_data()` --references--> `Preset`  [INFERRED]
  src/timer.rs → src/main.rs
- `refresh()` --calls--> `expanded()`  [INFERRED]
  src/settings.rs → src/main.rs

## Import Cycles
- 2-file cycle: `src/hub.rs -> src/tasks.rs -> src/hub.rs`

## Communities (17 total, 4 thin omitted)

### Community 0 - "pages.rs"
Cohesion: 0.16
Nodes (14): Hub, read(), battery(), city_time(), leap_year_calendar(), month_info(), MONTHS, moon() (+6 more)

### Community 1 - "render.rs"
Cohesion: 0.07
Nodes (31): Look, complete(), Pose, blend(), CLEAR, color(), eyes(), heat() (+23 more)

### Community 2 - "hub.rs"
Cohesion: 0.06
Nodes (52): calendar_rows_and_reminders(), deadline(), leave(), record(), reminder(), adjacent(), CITIES, Cmd (+44 more)

### Community 3 - "main.rs"
Cohesion: 0.06
Nodes (40): CLASS, create(), dismissal(), DISPLAY, draw(), ESCAPE, expanded(), FALLBACK (+32 more)

### Community 4 - "Ember product plan"
Cohesion: 0.05
Nodes (37): Local activities check, Active rendering and recovery, Demo, Phase 1 · Native Windows island, Release measurements, Remaining hardware checks, Checks, Phase 2 · Daily use (+29 more)

### Community 5 - "timer.rs"
Cohesion: 0.10
Nodes (27): Action, Activity, Clear, Collapse, Customize, Expand, Hide, Preset (+19 more)

### Community 6 - "ask.rs"
Cohesion: 0.21
Nodes (14): active(), cancel(), CLASS_NAME, close(), contains_pointer(), dialog(), finish(), get() (+6 more)

### Community 7 - "appearance.rs"
Cohesion: 0.06
Nodes (22): Apartment, Art, decode_image(), directory(), get(), load(), preview(), save() (+14 more)

### Community 9 - "media.rs"
Cohesion: 0.11
Nodes (13): CHANGED, Control, Next, Prev, Toggle, enter(), leave(), Player (+5 more)

### Community 10 - "tasks.rs"
Cohesion: 0.11
Nodes (10): CLASS_NAME, dialog(), display(), EPOCH, finish(), local_reminder_round_trip(), messages(), open() (+2 more)

### Community 12 - "extras.rs"
Cohesion: 0.09
Nodes (29): agenda(), Extra, job(), notifications(), Op, Ask, Clipboard, CopyAnswer (+21 more)

### Community 13 - "services.rs"
Cohesion: 0.17
Nodes (20): calendar(), calendar_times(), coordinates(), credential(), currency(), events(), expressions(), field() (+12 more)

### Community 17 - "tray.rs"
Cohesion: 0.15
Nodes (10): add(), CUSTOMIZE, data(), EVENT, HIDE, menu(), QUIT, remove() (+2 more)

## Knowledge Gaps
- **36 isolated node(s):** `Expand`, `Collapse`, `Hide`, `Primary`, `Clear` (+31 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 189 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Action` connect `timer.rs` to `pages.rs`, `hub.rs`, `main.rs`?**
  _High betweenness centrality (0.102) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Surface` (e.g. with `paint()` and `Panel`) actually correct?**
  _`Surface` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Expand`, `Collapse`, `Hide` to the rest of the system?**
  _36 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `render.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0673903211216644 - nodes in this community are weakly interconnected._
- **Why does `Cmd` connect `hub.rs` to `pages.rs`, `media.rs`, `extras.rs`, `timer.rs`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `Cmd` (e.g. with `Op` and `Control`) actually correct?**
  _`Cmd` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `hub.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05827505827505827 - nodes in this community are weakly interconnected._
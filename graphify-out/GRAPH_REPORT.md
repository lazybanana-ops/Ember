# Graph Report - ember  (2026-12-20)

## Corpus Check
- 31 files · ~27,986 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 1, .bgra 1, .xml 1)

## Summary
- 587 nodes · 1290 edges · 19 communities (15 shown, 4 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 71 edges (avg confidence: 0.77)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `d6543355`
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
- auto_hide.rs
- extras.rs
- services.rs
- AGENTS.md
- tray.rs
- motion.rs

## God Nodes (most connected - your core abstractions)
1. `Surface` - 31 edges
2. `messages()` - 29 edges
3. `update()` - 24 edges
4. `Page` - 21 edges
5. `Cmd` - 21 edges
6. `Action` - 21 edges
7. `get()` - 20 edges
8. `hit()` - 20 edges
9. `Look` - 17 edges
10. `paint()` - 16 edges

## Surprising Connections (you probably didn't know these)
- `paint()` --references--> `Look`  [INFERRED]
  src/render/pages.rs → src/appearance.rs
- `finish()` --calls--> `draw()`  [INFERRED]
  src/ask.rs → src/main.rs
- `finish()` --calls--> `update()`  [INFERRED]
  src/ask.rs → src/main.rs
- `Cmd` --references--> `Op`  [INFERRED]
  src/hub.rs → src/extras.rs
- `Cmd` --references--> `Control`  [INFERRED]
  src/hub.rs → src/media.rs

## Import Cycles
- 2-file cycle: `src/hub.rs -> src/tasks.rs -> src/hub.rs`

## Communities (19 total, 4 thin omitted)

### Community 0 - "pages.rs"
Cohesion: 0.17
Nodes (13): Hub, label(), battery(), city_time(), leap_year_calendar(), month_info(), MONTHS, moon() (+5 more)

### Community 1 - "render.rs"
Cohesion: 0.06
Nodes (34): Art, decode_image(), Look, complete(), Pose, pose(), ART_SIDE, blend() (+26 more)

### Community 2 - "hub.rs"
Cohesion: 0.05
Nodes (51): leave(), adjacent(), BODY_OFFSET, CITIES, Cmd, Add, Copy, Cycle (+43 more)

### Community 3 - "main.rs"
Cohesion: 0.08
Nodes (31): check(), CLASS, create(), dismissal(), DISPLAY, draw(), ESCAPE, expanded() (+23 more)

### Community 4 - "Ember product plan"
Cohesion: 0.05
Nodes (37): Local activities check, Active rendering and recovery, Demo, Phase 1 · Native Windows island, Release measurements, Remaining hardware checks, Checks, Phase 2 · Daily use (+29 more)

### Community 5 - "timer.rs"
Cohesion: 0.10
Nodes (29): UTILITIES, Action, Activity, Clear, Collapse, Customize, Expand, Hide (+21 more)

### Community 6 - "ask.rs"
Cohesion: 0.22
Nodes (13): active(), cancel(), CLASS_NAME, close(), contains_pointer(), dialog(), finish(), get() (+5 more)

### Community 7 - "appearance.rs"
Cohesion: 0.06
Nodes (21): Apartment, directory(), EMBER_ACCENT, get(), load(), preview(), save(), change() (+13 more)

### Community 9 - "media.rs"
Cohesion: 0.10
Nodes (14): CHANGED, Control, Next, Prev, Toggle, cover_art(), enter(), leave() (+6 more)

### Community 10 - "tasks.rs"
Cohesion: 0.11
Nodes (14): record(), commit(), Task, CLASS_NAME, dialog(), display(), EPOCH, finish() (+6 more)

### Community 11 - "auto_hide.rs"
Cohesion: 0.10
Nodes (15): arm(), busy(), display_changed(), EDGE_MS, enabled(), IDLE_MS, save(), sleeping() (+7 more)

### Community 12 - "extras.rs"
Cohesion: 0.09
Nodes (32): agenda(), busy(), calendar_rows_and_reminders(), deadline(), Extra, job(), notifications(), Op (+24 more)

### Community 13 - "services.rs"
Cohesion: 0.17
Nodes (20): calendar(), calendar_times(), coordinates(), credential(), currency(), events(), expressions(), field() (+12 more)

### Community 17 - "tray.rs"
Cohesion: 0.13
Nodes (12): add(), AUTO_HIDE, CUSTOMIZE, data(), EVENT, HIDE, menu(), menu_open() (+4 more)

### Community 19 - "motion.rs"
Cohesion: 0.26
Nodes (11): begin(), FRAME, frame_rate_independent_and_reversible(), Motion, point(), preferences(), reset(), schedule() (+3 more)

## Knowledge Gaps
- **36 isolated node(s):** `ember`, `Timer`, `Widgets`, `Tasks`, `Music` (+31 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 201 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Action` connect `timer.rs` to `pages.rs`, `hub.rs`, `main.rs`?**
  _High betweenness centrality (0.084) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `Surface` (e.g. with `paint()` and `Panel`) actually correct?**
  _`Surface` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ember`, `Timer`, `Widgets` to the rest of the system?**
  _36 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `render.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.060764587525150904 - nodes in this community are weakly interconnected._
- **Why does `Cmd` connect `hub.rs` to `pages.rs`, `media.rs`, `extras.rs`, `timer.rs`?**
  _High betweenness centrality (0.050) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `update()` (e.g. with `finish()` and `check()`) actually correct?**
  _`update()` has 7 INFERRED edges - model-reasoned connections that need verification._
- **Should `hub.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05472636815920398 - nodes in this community are weakly interconnected._
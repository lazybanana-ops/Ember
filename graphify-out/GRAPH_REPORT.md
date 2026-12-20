# Graph Report - ember  (2026-12-20)

## Corpus Check
- 32 files · ~27,586 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 2 file(s) not represented in the graph (top: (none) 1, .xml 1)

## Summary
- 624 nodes · 1385 edges · 19 communities (15 shown, 4 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 72 edges (avg confidence: 0.77)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `68c6bd70`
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
- get
- ember
- media.rs
- tasks.rs
- Layout
- extras.rs
- services.rs
- AGENTS.md
- tray.rs
- shelf.rs

## God Nodes (most connected - your core abstractions)
1. `messages()` - 42 edges
2. `Surface` - 30 edges
3. `update()` - 27 edges
4. `Page` - 21 edges
5. `Cmd` - 21 edges
6. `Action` - 21 edges
7. `hit()` - 19 edges
8. `tint()` - 17 edges
9. `paint()` - 17 edges
10. `Panel` - 15 edges

## Surprising Connections (you probably didn't know these)
- `paint()` --references--> `Canvas`  [INFERRED]
  src/ask.rs → src/ui.rs
- `finish()` --calls--> `update()`  [INFERRED]
  src/ask.rs → src/main.rs
- `Cmd` --references--> `Op`  [INFERRED]
  src/hub.rs → src/extras.rs
- `Cmd` --references--> `Control`  [INFERRED]
  src/hub.rs → src/media.rs
- `Transition` --references--> `Layout`  [INFERRED]
  src/render/transition.rs → src/main.rs

## Import Cycles
- 2-file cycle: `src/hub.rs -> src/tasks.rs -> src/hub.rs`

## Communities (19 total, 4 thin omitted)

### Community 0 - "pages.rs"
Cohesion: 0.17
Nodes (13): Hub, label(), battery(), city_time(), leap_year_calendar(), month_info(), MONTHS, moon() (+5 more)

### Community 1 - "render.rs"
Cohesion: 0.08
Nodes (22): Pose, ART_SIDE, blend(), CLEAR, color(), paint(), island_mark(), notch_mask() (+14 more)

### Community 2 - "hub.rs"
Cohesion: 0.05
Nodes (51): leave(), adjacent(), BODY_OFFSET, CITIES, Cmd, Add, Copy, Cycle (+43 more)

### Community 3 - "main.rs"
Cohesion: 0.06
Nodes (56): arm(), busy(), check(), display_changed(), EDGE_MS, enabled(), IDLE_MS, load() (+48 more)

### Community 4 - "Ember product plan"
Cohesion: 0.05
Nodes (37): Local activities check, Active rendering and recovery, Demo, Phase 1 · Native Windows island, Release measurements, Remaining hardware checks, Checks, Phase 2 · Daily use (+29 more)

### Community 5 - "timer.rs"
Cohesion: 0.10
Nodes (30): UTILITIES, Action, Activity, Clear, Collapse, Customize, Expand, Hide (+22 more)

### Community 6 - "ask.rs"
Cohesion: 0.17
Nodes (19): active(), cancel(), CLASS_NAME, close(), contains_pointer(), DETECT, dialog(), finish() (+11 more)

### Community 7 - "get"
Cohesion: 0.09
Nodes (23): directory(), EMBER_ACCENT, get(), load(), Look, preview(), save(), active() (+15 more)

### Community 9 - "media.rs"
Cohesion: 0.10
Nodes (14): CHANGED, Control, Next, Prev, Toggle, cover_art(), enter(), leave() (+6 more)

### Community 10 - "tasks.rs"
Cohesion: 0.11
Nodes (17): record(), commit(), Task, CLASS_NAME, dialog(), display(), EPOCH, finish() (+9 more)

### Community 11 - "Layout"
Cohesion: 0.12
Nodes (7): complete(), Layout, text_pages(), test_save(), exercise_tabs(), memory(), sample_surface()

### Community 12 - "extras.rs"
Cohesion: 0.08
Nodes (33): agenda(), busy(), calendar_rows_and_reminders(), deadline(), Extra, job(), notifications(), Op (+25 more)

### Community 13 - "services.rs"
Cohesion: 0.17
Nodes (20): calendar(), calendar_times(), coordinates(), credential(), currency(), events(), expressions(), field() (+12 more)

### Community 17 - "tray.rs"
Cohesion: 0.05
Nodes (20): tray_icon(), add(), AUTO_HIDE, CUSTOMIZE, data(), EVENT, HIDE, ITEMS (+12 more)

### Community 19 - "shelf.rs"
Cohesion: 0.14
Nodes (5): copy(), file_drop(), paste(), paths(), text()

## Knowledge Gaps
- **36 isolated node(s):** `Timer`, `Widgets`, `Tasks`, `Music`, `Shelf` (+31 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 216 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Action` connect `timer.rs` to `Layout`, `pages.rs`, `hub.rs`, `main.rs`?**
  _High betweenness centrality (0.077) - this node is a cross-community bridge._
- **Are the 6 inferred relationships involving `Surface` (e.g. with `paint()` and `Panel`) actually correct?**
  _`Surface` has 6 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Timer`, `Widgets`, `Tasks` to the rest of the system?**
  _36 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `render.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07727272727272727 - nodes in this community are weakly interconnected._
- **Why does `messages()` connect `main.rs` to `hub.rs`, `timer.rs`, `ask.rs`, `get`, `Layout`, `extras.rs`, `tray.rs`?**
  _High betweenness centrality (0.060) - this node is a cross-community bridge._
- **Are the 6 inferred relationships involving `update()` (e.g. with `finish()` and `check()`) actually correct?**
  _`update()` has 6 INFERRED edges - model-reasoned connections that need verification._
- **Should `hub.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.052917232021709636 - nodes in this community are weakly interconnected._
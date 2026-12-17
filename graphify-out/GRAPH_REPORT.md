# Graph Report - ember  (2026-12-17)

## Corpus Check
- 17 files · ~11,381 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1 file(s) not represented in the graph (top: (none) 1)

## Summary
- 227 nodes · 427 edges · 12 communities (8 shown, 4 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 11 edges (avg confidence: 0.75)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Ember product plan
- render.rs
- Layout
- main.rs
- Ember product plan
- timer.rs
- tests.rs
- appearance.rs
- ember
- AGENTS.md
- tray.rs

## God Nodes (most connected - your core abstractions)
1. `show()` - 20 edges
2. `messages()` - 16 edges
3. `Surface` - 16 edges
4. `Action` - 14 edges
5. `update()` - 13 edges
6. `Look` - 11 edges
7. `get()` - 11 edges
8. `State` - 11 edges
9. `cycles()` - 10 edges
10. `Layout` - 9 edges

## Surprising Connections (you probably didn't know these)
- `refresh()` --calls--> `expanded()`  [INFERRED]
  src/settings.rs → src/main.rs
- `refresh()` --calls--> `draw()`  [INFERRED]
  src/settings.rs → src/main.rs
- `cycles()` --calls--> `update()`  [INFERRED]
  src/settings.rs → src/main.rs
- `save_preview()` --calls--> `get()`  [EXTRACTED]
  src/render.rs → src/appearance.rs
- `show()` --calls--> `get()`  [EXTRACTED]
  src/render.rs → src/appearance.rs

## Import Cycles
- None detected.

## Communities (12 total, 4 thin omitted)

### Community 0 - "Ember product plan"
Cohesion: 0.18
Nodes (11): Beta questions, Build order, Customization, Ember product plan, Implementation outline, Interaction rules, Lightweight by default, Mascot import (+3 more)

### Community 1 - "render.rs"
Cohesion: 0.13
Nodes (11): blend(), CLEAR, color(), INK, label(), save_preview(), show(), Surface (+3 more)

### Community 2 - "Layout"
Cohesion: 0.14
Nodes (11): Action, Clear, Collapse, Customize, Expand, Hide, Primary, Quiet (+3 more)

### Community 3 - "main.rs"
Cohesion: 0.09
Nodes (25): CLASS, create(), dismissal(), DISPLAY, draw(), ESCAPE, expanded(), FALLBACK (+17 more)

### Community 4 - "Ember product plan"
Cohesion: 0.09
Nodes (19): Active rendering and recovery, Demo, Phase 1 · Native Windows island, Release measurements, Remaining hardware checks, Checks, Phase 2 · Daily use, Release measurements (+11 more)

### Community 5 - "timer.rs"
Cohesion: 0.16
Nodes (13): directory(), FIVE, load(), pause_resume_quiet(), restart(), save(), sleep_and_relaunch(), State (+5 more)

### Community 7 - "appearance.rs"
Cohesion: 0.08
Nodes (18): Apartment, Art, decode_image(), directory(), get(), load(), Look, preview() (+10 more)

### Community 17 - "tray.rs"
Cohesion: 0.16
Nodes (10): add(), CUSTOMIZE, data(), EVENT, HIDE, menu(), QUIT, remove() (+2 more)

## Knowledge Gaps
- **10 isolated node(s):** `ember`, `Expand`, `Collapse`, `Hide`, `Primary` (+5 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 98 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Action` connect `Layout` to `main.rs`, `timer.rs`?**
  _High betweenness centrality (0.082) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `update()` (e.g. with `cycles()` and `window_and_tray_lifecycle()`) actually correct?**
  _`update()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ember`, `Expand`, `Collapse` to the rest of the system?**
  _10 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `render.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12834224598930483 - nodes in this community are weakly interconnected._
- **Why does `show()` connect `render.rs` to `Layout`, `main.rs`, `appearance.rs`?**
  _High betweenness centrality (0.075) - this node is a cross-community bridge._
- **Should `Layout` be split into smaller, more focused modules?**
  _Cohesion score 0.13970588235294118 - nodes in this community are weakly interconnected._
- **Why does `get()` connect `appearance.rs` to `render.rs`, `Layout`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
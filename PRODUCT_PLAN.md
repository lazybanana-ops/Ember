# Ember product plan

Ember is a small desktop island for checking what’s happening and taking a quick action without leaving the current app. A personal mascot can keep you company or disappear entirely.

## Product commitments

- Treat low resource use as a release requirement. Measure the base island before adding widgets or dependencies.
- Keep all widgets, customization, imports, and exports free. No account, ads, or paid packs required.
- Work offline with settings and artwork stored locally. Avoid collecting activity history.
- Make the defaults useful immediately. Offer presets first and advanced controls on demand.
- Start on Windows, then evaluate macOS and Linux separately. Keep platform-specific code behind Rust interfaces.

## The first five minutes

1. Launch into a small top-center pill with the time and a built-in mascot. A one-time hint explains how to open and hide it.
2. Click to expand, choose a five-minute timer, then return to work. The pill shows the countdown. Click again to pause, resume, or cancel.
3. Open Customize, drop in a picture, adjust its crop and size, and preview the mascot celebrating a finished timer. Apply or cancel.
4. When time runs out, show a quiet completion message with Dismiss and Restart. Return to the prior display after a few seconds. Keep the finished timer available in the expanded view.
5. Quit and relaunch. Restore the layout, artwork, and timer state.

## Interaction rules

| State | Contents | Behavior |
| --- | --- | --- |
| Idle | Clock and optional mascot | Click or use a shortcut to expand |
| Active | Countdown or selected activity | Keep the primary action one click away |
| Brief alert | Completion message and optional reaction | Never steal keyboard focus |
| Expanded | Widget controls and settings button | Escape or click outside to collapse |
| Hidden | Tray icon only | Restore from tray or shortcut |

An open panel stays open when an event arrives. Show the alert inline. In compact mode, timer completion takes priority over the running timer, then media, then the clock. Let users pin a preferred activity. Suppress interruptions in quiet mode and hide during full-screen apps by default. Never cover an app with an invisible clickable rectangle.

## Customization

| Area | First public release | Later |
| --- | --- | --- |
| Appearance | Light, dark, and high-contrast presets, colors, opacity, corner radius, compact size | Fonts, borders, shadows, per-widget styling |
| Placement | Monitor, top or bottom edge, alignment, offset, reset position | Free placement and separate layouts per display |
| Widgets | Enable, disable, reorder, choose compact content | Multiple rows and conditional visibility |
| Mascot | Built-in, off, or imported PNG or WebP, crop, scale, left or right, optional motion | Animated artwork, sprite sheets, event-specific poses |
| Behavior | Shortcut, quiet mode, auto-collapse delay, reduced motion, optional startup | Scheduled work, gaming, and evening profiles |

Show changes in a live preview before applying. Provide undo, reset per section, and a tray command to restore a visible default layout even if the island is off-screen or transparent.

### Mascot import

Make one picture enough. Use the same image for idle, running, and finished states with optional subtle movement. Later, allow a different image for each state, falling back to idle for missing poses.

Validate file type, size, and decoded dimensions before accepting an image. Copy approved artwork into Ember’s app data so moving the original file is safe. Keep the previous mascot on error. Explain how to fix unsupported images. Allow replacement and removal.

For sharing, use a versioned preset containing settings and optional artwork. Preview before import, exclude personal paths and activity data, and accept only recognized data and media files. Never run scripts from a pack.

## Build order

Work on one phase at a time. At each checkpoint, demo the working feature, run the listed checks, and record release-build memory and CPU alongside the previous result. Resolve regressions before moving on.

| Milestone | Work | Ready when |
| --- | --- | --- |
| 0. Memory prototype | Compare the webview baseline with a native Rust clock and static mascot | Record idle measurements and select a renderer that stays below 15 MB before adding features |
| 1. Window behavior | Native Win32 pill, transparent edges, expand and collapse, tray recovery, display positioning | Peak sampled private working set stays below 15 MB. Nearby tabs remain clickable, typing stays in the foreground app, and the pill survives display scaling and monitor disconnects |
| 2. Daily use | Clock, timer, keyboard controls, alert priority, quiet mode | A timer ends once after sleep or relaunch and can be dismissed without a mouse |
| 3a. Appearance | On-demand native settings window, presets, live preview, local persistence | Apply, cancel, and reset work. Preferences survive restart and memory stays below 15 MB over ten open and close cycles |
| 3b. Personal mascot | Image import, crop, scale, placement, removal | A new user can import a picture, move the original, restart, and still see it |
| 4. Public beta | Full-screen behavior, accessibility, startup option, installer, performance checks | Testers can install, customize, hide, recover, and uninstall without instructions |
| 5. More activities | Media title and playback controls, battery and charging alerts, then quick notes | Each integration can be disabled and unavailable data leaves no empty space |
| 6. Sharing | Animated mascot packs, profile switching, preset import and export | A preset transfers between two machines and malformed packs leave settings intact |

Defer notification mirroring, cloud sync, a marketplace, and executable extensions. Revisit after learning which activities people use regularly.

## Implementation outline

- **Rust and Cargo** build a single Windows executable. Use `windows-sys` for Win32 bindings. Keep widget state and display priority in Rust.
- **Window and input** use a per-monitor DPI-aware Win32 message loop. Keep the island topmost without taking keyboard focus. Recalculate placement from the primary work area when displays change. Restore the tray icon after Explorer restarts.
- **Rendering** uses GDI and `UpdateLayeredWindow` for both the pill and panel. Use per-pixel transparency, draw only when content changes and release temporary drawing surfaces immediately. Keep supersampling bounded at high DPI.
- **Settings and artwork** use native controls on demand. Keep a small versioned local settings file. When artwork import ships, use Windows Imaging Component for supported formats, validate decoding and scale before caching.
- **Timer** stores a deadline while running and remaining duration while paused. Recalculate on wake and startup. Record completion to avoid duplicate alerts.

## Lightweight by default

Keep the normal build independent of Node, a browser runtime and background helper processes. Add dependencies only after measuring their effect on idle and active memory.

- Keep only the island window alive by default. Create settings on demand and destroy it on close. Load the editor separately.
- Use native change events where available. Disabled widgets should run no timers, listeners, or background tasks. Avoid continuous system monitoring.
- Show hours and minutes by default. Schedule updates at minute boundaries. Refresh a visible countdown once per second and use a single deadline alarm when hidden.
- Use a static mascot by default. Downsample imports to display size while preserving enough detail for scaling. Load only the active artwork. Stop animation playback when hidden. Make continuous effects and blur opt-in.
- Keep assets local. Ship one small mascot, system fonts, and only the icons in use. Keep additional packs optional.

### Proposed Windows release budgets

Use decimal MB. Record the machine and measured results in the [Phase 1 report](PHASE_1.md) and subsequent checkpoint reports.

| Metric | Initial target |
| --- | --- |
| Idle CPU, static island | Under 0.1% of total CPU on average |
| Idle memory | Aim for under 10 MB |
| Peak sampled memory, all states | Under 15 MB (15,000,000 bytes) combined private working set, including descendants |
| Compressed installer | Under 10 MiB |

Run the optimized executable outside a debugger. After one minute of warmup, sample private working set and CPU for five minutes with `scripts/Measure-Ember.ps1`. Report the mean and maximum. Test expansion, collapse, hide and tray recovery. Include the timer, imported art, settings and animations as they ship. Record GPU activity for animations.

Before building more widgets, confirm the idle sample stays below the limit and repeat expansion ten times. Include high-DPI and multi-monitor checks. Sample active states separately since a five-second interval may miss short allocation peaks. If memory grows between cycles, inspect native handles, drawing surfaces and image lifetimes before proceeding.

## Beta questions

Ask five people to start a timer, import a mascot, and hide and restore Ember without coaching. Record where they hesitate. After a week, ask what they kept visible, when Ember got in the way, and which action they wished was one click away. Use those answers to choose the next widget.

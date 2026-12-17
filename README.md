# Ember

Ember is a lightweight Windows desktop island with a clock and five-minute timer. It uses Rust, Win32 and GDI in one executable. It has no browser runtime, JavaScript build step or companion DLL.

## Run

Open `target\release\ember.exe` after building. Click the clock to expand. Hover over the right-hand icons to see their labels. From top to bottom they collapse the panel, open Customize and hide Ember to the tray. Escape or clicking outside also collapses the panel. Click the tray icon to restore Ember, or right-click the icon or island for more options.

### Timer and shortcuts

Press **Ctrl+Alt+E** to open Ember even when hidden. The long mark around the mascot shows the current minute. Click **Start 5 min** or press **Ctrl+Alt+P** to start. Each lit mark now represents five seconds remaining. Press **Esc** to collapse the panel and watch the countdown. Reopen the panel to use these shortcuts.

| Shortcut while open | Action |
| --- | --- |
| Ctrl+Alt+P | Start, pause, resume or restart |
| Ctrl+Alt+D | Cancel or dismiss |
| Ctrl+Alt+Q | Toggle quiet mode |
| Esc | Collapse without stopping the timer |

The clock returns five seconds after completion. Quiet mode skips the brief alert. Open the panel to dismiss or restart a finished timer in either mode. Hidden timers stay hidden. If another app owns a shortcut, use the corresponding button.

Ember keeps the current timer and quiet mode in `%LOCALAPPDATA%\Ember\timer.txt`. A running timer continues across sleep and restarts using the system clock. A paused timer keeps its remaining time. A finished timer stays available without repeating the alert.

### Customize

Open the island and click the sliders icon, or right-click the tray icon and choose **Customize**. Click a value to cycle through options. The compact island previews changes as you work. Choose dark, light or high contrast, then adjust accent, opacity, corners and width.

Drop one PNG or WebP from File Explorer onto the settings window. Use **Zoom** and **Crop X/Y** to frame the square crop, **Picture size** to change its display size and **Side** to place it. **Mascot** switches between Ember, off and your picture. WebP needs Windows decoder support. Use a 512 × 512 PNG for the most predictable result. The maximum is 2 MiB, 1,024 pixels per side and 524,288 pixels total.

**Undo** reverses the last change. **Cancel**, Escape or closing the window discards the preview. **Apply** saves the settings and a resized copy of the picture in `%LOCALAPPDATA%\Ember\look.bin`. You can move the original afterward. **Remove picture** or **Reset mascot** followed by Apply clears the saved copy. **Restore default layout** in the tray menu returns to the built-in mascot and keeps your picture available.

## Build and test on Windows

Use a Rust installation with the MSVC linker and Windows SDK, or the GNU alternative below. Quit the running instance before replacing its executable.

```powershell
cargo build --release --locked
cargo test --release --locked -- --nocapture
cargo fmt --check
```

The window test briefly shows a real non-activating island and registers a test tray icon. Run on an interactive Windows desktop. To inspect frames, set `$env:EMBER_PREVIEW = '1'` for the test run. The tests save the app's own drawing buffers to `target/pill.bmp` and `target/panel.bmp`.

### GNU alternative

For the x64 Windows GNU toolchain with LLVM-MinGW on PATH, use a PowerShell session with the following settings. This is the configuration used for the Phase 1 benchmark.

```powershell
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = 'rust-lld'
$env:RUSTFLAGS = '-Clinker-flavor=ld.lld -Clink-self-contained=yes'
cargo +stable-gnu build --release --locked
cargo +stable-gnu test --release --locked -- --nocapture
```

## Measure

With the release app running, execute `./scripts/Measure-Ember.ps1` in PowerShell. If multiple builds are running, supply `-EmberId` with the native process ID. The script waits 60 seconds, samples for five minutes and reports whether every observed private working set was below 15,000,000 bytes.

See the [product plan](PRODUCT_PLAN.md), [Phase 1 measurements](PHASE_1.md), [Phase 2 checks](PHASE_2.md) and [Phase 3 checks](PHASE_3.md).

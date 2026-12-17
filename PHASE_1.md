# Phase 1 · Native Windows island

The root build produces a single 256,000-byte Rust and Win32 executable. Both views use GDI and a layered window. The executable links only to system DLLs.

## Demo

Run `target\release\ember.exe`. Click the clock to expand. Click the chevron, press Escape or click outside to collapse. Choose **Hide to tray**, then click the tray icon to restore at the top center. Right-click the icon or the island for **Show and recenter Ember**, **Hide Ember** and **Quit Ember**. Running Ember again also restores a hidden island.

## Release measurements

Windows 11 Pro, AMD Ryzen 5 5500U, 16 GB of RAM, 125% display scale. Tested on December 17, 2026 with Rust 1.100.1 for Windows GNU and LLD. All MB figures are decimal. See [build and measurement instructions](README.md).

| Idle build | Mean private working set | Peak sampled private working set | Mean total CPU |
| --- | ---: | ---: | ---: |
| Previous Tauri and WebView2 release, including descendants | 90.43 MB | 94.81 MB | 0.2304% |
| Minimal native clock and static face, without panel or tray | 1.31 MB | 1.36 MB | 0.0000% |
| Native Phase 1 release with panel and tray | 1.69 MB | 1.75 MB | 0.0030% |
| Current goal | Under 10 MB | Under 15 MB | Under 0.1% |

The project uses **private working set** to measure resident memory attributable to Ember. All 59 native samples passed the 15 MB limit. The minimum was 1,662,976 bytes, the mean was 1,688,385 bytes and the maximum was 1,753,088 bytes. No child processes were observed. Mean private memory fell 98.1% from the previous webview release.

The script samples Windows process counters about every five seconds for five minutes after a one-minute warmup. It includes descendants and computes CPU use as a fraction of all logical processors. A zero reading means no measurable increase at the reported precision. Sampling can miss brief peaks.

**Total working set** includes shared pages, including Windows DLLs. One separate process check during this run reported 18.00 MB total working set and a 19.56 MB high-water mark. The process exceeds 15 MB by that definition. Ember leaves shared page management to Windows.

The historical webview run followed one expansion. The new idle measurement starts with the compact island. The earlier prototype measured a smaller feature set, and its measurement interval partially overlapped the webview measurement. These results describe this test machine.

## Active rendering and recovery

The optimized Windows test process sampled its own private working set while drawing, including temporary bitmap storage. The test process is separate from the idle release app.

| Check | Observed result |
| --- | ---: |
| Highest sample after expanding in ten cycles | 1.36 MB |
| Highest sample during rendering at 125% scale | 2.96 MB |
| Highest sample during rendering from 100% through 400% simulated scale | 4.73 MB |
| GDI handle growth after ten expand and collapse cycles | 0 |

All three release tests passed. Windows hit testing identified the center of the pill and excluded all four transparent corners. The window stayed out of the foreground. Tests registered a real tray icon, sent window messages for expansion, Escape, hiding and tray restoration, and verified the restored position. They checked placement across different work areas and rendered the expanded panel at eight scales. The helper could not target the live tool window, so the visual check used snapshots of Ember's own drawing buffers.

## Remaining hardware checks

Verify typing in another app and clicking adjacent browser tabs, clicking outside the panel, using the actual Explorer tray menu, changing DPI in Windows and unplugging the primary display. Automated message and geometry checks cover the underlying code but cannot verify these physical interactions. Phase 2 has not started.

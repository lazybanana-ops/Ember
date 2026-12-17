# Phase 3 · Appearance and personal mascot

December 17, 2026 · Windows 11 Pro · AMD Ryzen 5 5500U · Windows GNU release with LLD · 125% desktop scaling. See [Customize](README.md#customize) for the demo.

## Release measurements

Decimal MB of private working set, with descendants included in the idle benchmark.

| Build | Idle mean | Idle peak | Mean total CPU |
| --- | ---: | ---: | ---: |
| [Phase 2](PHASE_2.md) | 1.21 MB | 1.25 MB | 0.0104% |
| Phase 3 | 1.24 MB | 1.27 MB | 0.0030% |

The first run ended early when the process exited. No matching Windows application crash entry was found. The cause remains unknown. After relaunch, Measure-Ember.ps1 completed a one-minute warmup and five minutes of sampling. Across 59 samples with no children, private memory averaged 1,235,118 bytes and peaked at 1,265,664 bytes. Total working set including shared pages peaked at 13,373,440 bytes during that run.

## Active checks

Six release tests passed. Ten settings cycles exercised preview, section reset, undo, Apply, Cancel, picture replacement and removal, and loading the saved copy after renaming the source. The test cleared in-memory preferences before reloading the file in the same process. It used a temporary directory. Invalid preference records were rejected.

The 1 × 1 PNG run peaked at 1,826,816 bytes during settings checks. With EMBER_TEST_PNG pointing to a 1024 × 512 transparent PNG, ten imports peaked at 1,957,888 bytes including a sample while the Windows decoder was alive. Drawing peaked at 3,313,664 bytes at desktop scale and 5,054,464 bytes through simulated 400% scaling across runs. A separate 2.53-second release lifecycle stress test averaged approximately 3.69% of total CPU including settings, imports, tray, timer and high-DPI rendering.

These are sampled observations. The live preview loop could not complete while Customize was open. Active measurements come from the optimized test executable. Physical drag and drop, WebP codec availability, a full process restart with imported artwork and physical monitor changes remain unverified.

## Storage

The Windows Imaging Component decodes the first frame on import. Ember stores a versioned record with a BGRA copy up to 192 pixels on its longest side. Preview and undo share immutable pixels. No original path is required. Cropping and zoom use the resized copy, so high zoom can soften detail.

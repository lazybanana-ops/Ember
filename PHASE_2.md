# Phase 2 · Daily use

December 17, 2026 · Windows 11 Pro · AMD Ryzen 5 5500U · optimized Windows GNU build with LLD. See the [keyboard demo](README.md#timer-and-shortcuts).

## Release measurements

Decimal MB of private working set including descendants. No children were observed. CPU is the mean share of total processor time.

| Run | Mean MB | Peak MB | CPU |
| --- | ---: | ---: | ---: |
| [Phase 1 idle](PHASE_1.md) | 1.69 | 1.75 | 0.0030% |
| Phase 2 idle | 1.21 | 1.25 | 0.0104% |
| Expanded countdown and completion | 1.25 | 1.25 | 0.0814% |
| Compact countdown and completion | 1.20 | 1.20 | 0.0245% |

Measure-Ember.ps1 took 58 idle samples over five minutes after a minute of warmup. Mean and maximum were 1,206,272 and 1,245,184 bytes. Idle CPU rose by 0.0074 percentage points and remained below 0.1%. Each active run used four samples over about 15 seconds with an isolated deadline 12 seconds from launch. The expanded run ended with quiet mode enabled unexpectedly. Completion was recorded, but the initial exact-state assertion failed. The compact run passed with quiet mode off.

Total working set including shared pages peaked at 14,675,968 bytes during the idle run and 14,438,400 during the expanded run. Windows controls shared residency. These observations cannot guarantee an absolute cap.

## Checks

All five release tests passed on the interactive desktop. Ten expansion cycles had stable GDI handles. Sampling inside the release test renderer captured 2,981,888 private bytes at desktop scale and 4,743,168 through simulated 400% scaling. These test-process samples complement the slower process counters, which can miss transient allocations.

Tests covered pause and resume, quiet mode, hidden expiry, display changes, transparent corners, tray recovery and keyboard commands. A separate executable run loaded an overdue deadline, saved completion, relaunched without rewriting it and cleared it through the keyboard message handler. Real sleep and physical monitor disconnects remain untested. Keyboard checks sent Windows messages directly, so conflicts with shortcuts registered by other apps remain possible.

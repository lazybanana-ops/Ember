# Local activities check

December 17, 2026 · Windows 11 Pro · AMD Ryzen 5 5500U · 125% scaling · optimized GNU release. See the [usage guide](README.md).

| Scenario | Mean private MB | Peak private MB | Mean total CPU |
| --- | ---: | ---: | ---: |
| Previous island, short idle check | 1.29 | 1.29 | Below measurement precision |
| Updated island, short idle check | 1.28 | 1.29 | Below measurement precision |
| Ten passes through all five tabs | 1.91 | 2.02 | 0.3063% |
| Release test while drawing through 400% scaling | — | 6.25 | — |

The idle check used Measure-Ember.ps1 with five seconds of warmup and 30 seconds of sampling. Seven samples showed no descendants. The active check used a separate local data folder and sampled the single process after each of 50 tab changes. The automated driver ran at the island's DPI. It verified a saved 25-minute preset and a reminder marked as delivered. These short checks do not replace a full five-minute idle benchmark.

The project measures decimal MB of private working set. Windows also counted shared pages in its total working set. Total peaks were 11.79 MB idle and 23.14 MB during the tab exercise. The private limit passed in the sampled scenarios. Sampling can miss transient allocations.

All 11 release tests passed. The UI checks covered task creation, checkboxes, native file-drop messages, duplicate handling, shelf removal, presets, widgets, calendar and active media detection. Music commands were not sent to the user's player. The tests left the system clipboard untouched. Physical file dragging and pasting into a different app remain unverified.

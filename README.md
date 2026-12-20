# Ember

Ember is a native Windows desktop notch built with Rust, Win32 and GDI. During a focus session the compact view shows the time remaining.

## Run

Open `target\release\ember.exe`. Move the pointer to the **top center of your primary screen** to reveal Ember. Hover over the island to peek, then move away to hide it again. Click to keep the panel open. Click the top-right arrow to collapse or the gear to customize Ember.

**Auto-hide when idle** is on by default. Right-click the island or its tray icon to turn it off and keep the compact island visible. Ember remembers your choice. Running and paused timers, brief alerts and the Customize preview stay visible.

Use **Hide Ember** or the down arrow in the top row to disable hover reveal until you click the tray icon or press **Ctrl+Alt+E**.

Use the top row of icons or the scroll wheel to change pages. Hover over an icon to see its label. Click the week or clock on the right to open the full calendar. Click again to go back.

The kitten’s eyes follow the pointer and smile before the panel springs open. In the dark theme, choose **Customize → Glow** to switch between animated Fire, the blue Aurora glow and Off. The fire gradient brightens on hover and fades as the controls appear. Ember follows the Windows animation effects setting.

| Shortcut | Action |
| --- | --- |
| Ctrl+Alt+E | Open Ember, including when hidden, or collapse it |
| Ctrl+Alt+Space | Open Ask Ember |
| Ctrl+Alt+P while open | Start, pause, resume or restart the focus timer |
| Ctrl+Alt+D while open | Cancel or dismiss the timer |
| Ctrl+Alt+Q while open | Toggle quiet mode |
| Esc | Close the editor or collapse the panel |

If another app owns a shortcut, use the buttons.

### Timer and widgets

Choose a duration from 1, 3, 5, 10, 15, 25, 45 or 60 minutes. A running timer continues across sleep and restart. A paused timer keeps its remaining time. Completion updates Focus today. Quiet mode skips brief alerts, and a hidden timer stays hidden.

Click either widget heading to cycle through 11 options. The left and right halves of Water subtract and add 250 ml. The 2 L meter and focus statistics reset daily. Battery uses Windows power status. Calendar opens the month, Tasks opens the list, and This week opens Today. Countdown shows days to New Year. Moon gives approximate illumination.

World clock, Weather and Next prayer share a city. Use either side of the world clock or prayer time to step between 12 choices. UTC uses Greenwich coordinates. Next prayer is an **estimate** using [solar angle calculations](https://praytimes.org/docs/calculation), 18° dawn, 17° night, standard shadow length for Asr and angle-based high-latitude limits. Local timetables can differ. Weather sends the selected city's coordinates to [Open-Meteo](https://open-meteo.com/en/docs) only when you click the right half to load or refresh. The left half changes the city.

### Tasks and Today

Choose **+ Task** to enter a title and an optional local reminder such as `2026-12-21 16:30`. Press Enter to save. Click a circle to toggle completion, the title to edit, or × to remove. Arrows page through longer lists. Click the bell to open Today.

Today combines upcoming tasks, synced events and recent Ember alerts. **Sync** reads the next seven days from Google Calendar's primary calendar, up to 48 events. Synced events also appear as read-only rows in Tasks. Click one to see the month. Timed reminders are scheduled ten minutes before each start while Ember is running. Sync again to refresh changes. The calendar cache and alert history last for this session.

**Alerts** requests permission to read recent Windows notification titles on supported packaged installations. The standalone app still shows Ember's own alerts. Windows notification titles are cleared when leaving Today.

### Music and Shelf

Start playback in an app that supports Windows media sessions. Open Music to see the title, artist, available album art and progress, skip tracks or toggle playback. Ember releases the media connection when you leave Music.

Drag files or folders from Explorer onto the notch, or copy them in Explorer and click **Paste** in Shelf. Click a row to copy the file to the clipboard and paste it at the destination. Moving an original breaks its saved path. Removing a row leaves the original untouched.

### Clipboard

Enable Windows clipboard history with **Win+V**. Click **Load** to read text from the 25 most recent history entries. Ember skips non-text items and entries over 8,192 UTF-16 units. Click a row to copy it. Leaving Clipboard clears Ember's copy. The Windows history remains under Windows control.

### Ask Ember and Translate

Press **Ctrl+Alt+Space** or choose Ask in the last tab. Use **Tab** to toggle translation and type the target language in the top field. Enter sends, Shift+Enter adds a line, and Esc closes the input. Click the left or right side of long answers to turn pages. Copy copies the entire answer. New clears the conversation.

- End arithmetic with `=` for a local preview. Try `(3+2)*4 =` or `200*15% =`.
- Type `100 USD to EUR =` to look up the latest published rate from [Frankfurter](https://frankfurter.dev/). Only the currency pair is sent. The amount is calculated locally.
- Other questions and translations use [Gemini](https://ai.google.dev/api/generate-content). Questions include up to four previous question and answer pairs. Translation sends the text and target language. Responses appear when complete. Leaving Ask clears the in-memory conversation.

### Optional Google connections

Set environment variables in the process that launches Ember. Quit the old instance through the tray first. Keep credentials out of source files and chat. Service quotas and charges depend on your account.

| Variable | Used for |
| --- | --- |
| `GEMINI_API_KEY` | Ask and Translate |
| `EMBER_GEMINI_MODEL` | Optional Gemini model ID, defaults to `gemini-3.5-flash` |
| `EMBER_CALENDAR_TOKEN` | Google OAuth access token for [listing calendar events](https://developers.google.com/workspace/calendar/api/v3/reference/events/list), with the read-only calendar events scope |

Ember does not store these credentials. Renew an expired access token externally and relaunch. No Google account is needed for the local tools.

### Customize and storage

Click the gear or choose **Customize** in the tray menu. Cycle through Classic, Floating and Glass. Glass uses a translucent tinted surface. Change theme, accent, opacity, corners, width and mascot. The **Ember** accent adds warm orange controls. **Kitten** shows a blinking face on the compact island and the flame kitten on the timer. **Off** shows the clock. **Spirit** and **Picture** add an avatar beside the clock.

Drop a PNG or WebP onto Customize. Adjust Zoom, Crop X/Y, Picture size and Side. WebP needs Windows decoder support. A 512 × 512 PNG works well. The maximum is 2 MiB, 1,024 pixels per side and 524,288 pixels total. Undo reverses the last change. Cancel discards the preview. Apply saves a resized copy. Remove picture or Reset mascot followed by Apply clears the copy.

The standalone build keeps `timer.txt`, `activities.txt`, `auto-hide.txt` and `look.bin` under `%LOCALAPPDATA%\Ember`. Tasks and shelf paths each hold up to 48 entries. The app does not upload these lists, clipboard items or notification history.

### Optional Windows package

Run `./scripts/Stage-Package.ps1` after building to prepare an unpacked x64 development package in `target\package`. This only stages the files. [Windows notification access](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener) requires package identity, the manifest capability and user consent. On a Windows development machine already configured to allow local packages, quit Ember and use `Add-AppxPackage -Register .\target\package\AppxManifest.xml` to register it. Launch the installed app from Start, choose Today and click Alerts. The unpackaged executable does not gain package capabilities through registration.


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

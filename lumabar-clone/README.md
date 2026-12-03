# LumaBar 1.2.31 — functional reconstruction (lumabar-clone)

A Windows 11 dock rebuilt from the forensic extraction of `lumabar-1.2.29-64-bit.msi`.

This is **not** a "clean-room rewrite": the React frontend is the original bundle,
with a small, documented set of frontend edits (§4), and the Rust backend is a behavioural
reconstruction of the reachable Tauri command surface. What changed is the part
that made the original dangerous, plus every fabricated value that used to hide
behind it.

## 1. What is preserved exactly

| Asset | Origin |
| :--- | :--- |
| `dist/index.html`, `dist/assets/*.js`, `*.css` | Original Vite/React build recovered from the MSI |
| SF Pro Display fonts, icons, vendor logos | Original bundle |
| 252 Tauri command names | Recovered from the 1.2.31 frontend bundle and routed by the backend |
| Window layout, DWM thumbnails, click-through region | Reimplemented in `win32.rs` |

The UI is the shipped product. See §4 for the remaining frontend edits and for
the network endpoints the bundle still contains.

## 2. What is deliberately not reproduced

| Capability in the original | Status here |
| :--- | :--- |
| `CryptUnprotectData` over Cursor/Chromium `Local State` + `state.vscdb` | Absent. No other application's files are read. |
| `SetWindowsHookExW(WH_KEYBOARD_LL)` global keyboard hook | Absent. |
| `claude-code/2.0.0` user-agent impersonation toward `api.anthropic.com` | Absent. |
| License/telemetry calls to `license.lumabar.xyz`, `ask.lumabar.xyz` | Absent. Local licence state only. |

`tests/no_mocks.rs` fails the build if any of those markers reappear in `src/`.

## 3. Real data only

There is no offline demo data. When a source is unavailable the widget reports
the absence instead of a plausible number.

| Module | Real source | When unavailable |
| :--- | :--- | :--- |
| `audio.rs` | Core Audio `IAudioEndpointVolume` (COM) | `available: false` |
| `media.rs` | GSMTC `GlobalSystemMediaTransportControlsSessionManager` | `sessionActive: false`, `title: null` |
| `voice.rs` | `winmm` `waveIn*` capture at 16 kHz mono | `status: "error"`, no file written |
| `network.rs` (Wi-Fi) | `netsh wlan` interfaces/profiles/networks | empty list |
| `network.rs` (Ethernet) | `Get-NetAdapter` | empty list |
| `network.rs` (Bluetooth) | `Get-PnpDevice` + Bluetooth battery property | `battery: null` |
| `weather.rs` | Open-Meteo + ipapi.co | typed error |
| `crypto.rs` | Binance `ticker/24hr` + `klines`, CoinGecko markets fallback | empty list (no fixed prices) |
| `forex.rs` | open.er-api.com | `rate: null` + `error` |
| `sysinfo_monitor.rs` | `sysinfo` CPU/RAM/disks, `Components` for thermals | `celsius: null` (never 42 °C) |
| `system.rs` (brightness) | WMI `WmiMonitorBrightness`/`WmiMonitorBrightnessMethods`, then Dxva2 `Get/SetMonitorBrightness` for the foreground monitor | `null`; the tile says the screen cannot be dimmed |
| `audio.rs` (outputs/sessions) | Core Audio endpoint enumeration, `IPolicyConfig`, `IAudioSessionManager2` | empty list |
| `audio.rs` (microphone) | capture endpoint `IAudioEndpointVolume` | `null` |
| `screen_time.rs` | foreground process sampler (1 s, idle > 5 min skipped), persisted per day/hour | zeros until the first sample |
| `journal.rs` | focus sessions and numeric history points written by the app itself (`journal.json`) | empty lists and `{rounds: 0, secs: 0}` |
| `storage_scan.rs` | real bounded scan of a drive's direct children (6 s budget, reparse points skipped, 5 min cache) | `truncated: true` when the budget ends; `error` when the drive is unreadable |
| `taskbar_badges.rs` | UI Automation over the Windows 11 taskbar peers (`TaskListButtonAutomationPeer`), resolved to windows by AUMID, path, label or process | `[]` when no button reports a badge |
| `jump_list.rs` | Shell `IApplicationDocumentLists` Recent/Frequent categories (`IShellItem` title, path and icon) | `{categories: []}`; `not_configured` without an AppUserModelID |
| `whatsapp.rs` | WhatsApp Desktop window through UI Automation: unread count, icon and chat list | `{found: false, unread: 0, icon: null, messages: []}` when closed |
| `hotkeys.rs` | `RegisterHotKey` on a dedicated thread for LumaBar's own bindings (`Alt+T`, `Alt+Space` by default); emits `hotkey` with the binding id | one `{id, error}` entry per binding when Windows refuses a shortcut |
| `win32.rs` (USB) | `GetLogicalDrives` + `GetDriveTypeW` + `IOCTL_STORAGE_EJECT_MEDIA` on the first removable volume | `{ok:false, supported:true, message}` when no drive is present or files are open |
| `leetcode.rs` | LeetCode GraphQL | `status: "not_configured"` / `"error"` |
| `github.rs` | GitHub REST/GraphQL with the user's token | `status: "not_configured"` / `"error"` |
| `unsplash.rs` | Unsplash API with the user's key | `photos: []` + `error` |
| `ai_usage.rs` | DeepSeek balance, OpenAI org usage | `rows: []` + explanatory `message` |
| `ocr.rs` | `Windows.Media.Ocr` over the screenshot file, with the installed OCR language pack | rejected promise with the Windows OCR error |
| `calendar.rs` | ICS feeds in `calendar_feeds.json`; sync writes the `ics` rows in `signals.db` | per-feed error; the last good rows stay until a successful sync |
| `opencode.rs` | read-only SQLite `message`/`session_message` rows from the OpenCode CLI | `status: "missing"` / `"error"` |

### AI usage: user credentials only

`ai_usage` accepts keys the user enters in the UI. Providers without a public
usage endpoint (Anthropic, Gemini, GLM, Grok, Cursor) return an explicit
message instead of invented token counts.

### Native settings that used to be constants

`system.rs` implements the per-user startup `Run` entry, the battery-saver
flag, the locale's 12/24-hour setting, WMI panel brightness, Dxva2 external
monitor brightness and registered Windows alert sounds.

### Screenshots, OCR, calendar and the app catalog

- `capture_screenshot`/`capture_region`/`capture_window_at` save a PNG **and**
  publish the same BGRA frame as `CF_DIB`, so the native toast's “copied to
  clipboard” is true for Paint, Word and Teams, not only for file paste.
- `ocr_copy_text` runs `Windows.Media.Ocr` locally over that PNG, joins the
  recognized lines with CRLF and copies them as text. No image leaves the PC.
  The worker initializes its own COM apartment before WinRT activation, so the
  OCR command does not depend on the UI thread having done it.
- `calendar_feeds` keeps ICS URLs in `calendar_feeds.json`. Add/remove/sync fetch
  the feeds on a worker thread, unfold and parse `VEVENT`s, expand the next 120
  days of daily/weekly/monthly/yearly recurrence, and replace the `ics` rows in
  `signals.db`; the Calendar widget then reads them through `signals_events`.
  Each feed owns the key prefix `ics:<feed-id>:`, so its rows are replaced
  independently: a failed feed keeps its last good events while the other feeds
  still update, and removing a feed deletes only that feed's rows.
- `warm_app_catalog`/`get_app_catalog` add Store/MSIX apps from
  `Get-StartApps`, with the real `shell:AppsFolder\<AppUserModelID>` path, so
  Calculator, Photos or Settings appear next to classic Start Menu apps.
- `file_index::init` watches each fixed drive with
  `ReadDirectoryChangesW`; changes debounce into a rebuild, so Search sees a
  file created after the first scan. The initial full walk and exclusions are
  unchanged.
- `windows_attention` now registers an out-of-context
  `SetWinEventHook(EVENT_SYSTEM_ALERT)` and emits `window-attention`, instead
  of returning a permanent null; `appmenu_placement` echoes the real bar-top
  placement request instead of a silent null.
- `installer_stub_programs` maps a dropped `\installer\{GUID}\` bootstrap to
  the installed Start Menu shortcut with the same executable name; unmatched
  paths are omitted rather than guessed. `audio.rs` lists and switches real playback devices
(`IPolicyConfig`), lists per-application sessions with their real volume and
mute state, and mutes the capture endpoint. The main process also emits
`audio-changed`, `audio-devices-changed`, `mic-changed` and
`energy-saver-changed` so the dock updates without reopening a popover.

## 4. Frontend edits and residual network surface

### Popover geometry

Popover windows are sized with the **webview's** `devicePixelRatio`, not the
window DPI. On the test machine they differ (1.25 vs 1.3375), and using the
window value ate the 14 px margin and clipped every panel; the calendar grid
collapsed into overlapping columns because the panel was 6.5 % narrower than
its layout. Geometry is applied after `show()` and repeated for ~700 ms, because
WebView2 ignores a resize that lands while the controller is still hidden (the
first popover used to stay at the 420×380 default).

`LUMABAR_SELFCHECK=all` opens all 111 widget popovers one by one and writes a
PNG of each to `%TEMP%\lumabar_all`.

`LUMABAR_SELFCHECK=capture` opens fourteen surfaces plus the gallery and writes
a PNG of each popover with the size it actually received to
`%TEMP%\lumabar_caps`, which is how the fix was checked.

### Frontend edits

Most of the fixes that used to live in this clone are native in the 1.2.31
bundle: the null-temperature guard, the popover-safe `Ay` fallback, native
popover sizes (`tT`), the bar-tile click wrapper, the media subscription,
language boot and minimized-window filtering. `src-tauri/tests/bundle_patches.rs`
guards those behaviours; `scripts/patch-frontend.py` does not duplicate them.

The script applies only the edits that the shipped bundle still lacks:

| Edit | Why |
| :--- | :--- |
| Todos/Notes accept an unhydrated store and no longer rehydrate on open | opening the popover could clear or reload items |
| Quick Toggles accepts a missing/partial radio payload and shows the available toggles | the two radio commands are asynchronous and can arrive separately |
| Battery/clock style variants reuse their parent panel | the variants otherwise opened a blank popover |
| Showcase preset, Apps card width and dock overflow anchor | static HTML/CSS additions with their own markers |
| Dock overflow UI: edge fade and scroll arrows | the stock bar scrolls horizontally but hides the scrollbar, so an overfull dock looked clipped; `scripts/dock-ui.js` adds the two affordances without changing the Muuri layout. |
| Native dock region keeps at least half the window visible | the frontend headroom can exceed the bar top at smaller dock sizes and used to clip the top of the icons |

The script is idempotent: a second run only prints `already patched`. If a
minified marker is missing or duplicated, the script exits with an error
instead of silently skipping the edit.

The Stripe tile's locked preview still shows the registry sample (`amount: 12450`
→ **$3.1k**). It was patched at first and then reverted: the tile is rendered
with `locked: true` and `blur-[2px] opacity-70`, so the figure is a placeholder
behind a lock, not a value the backend reports — `revenue_status` returns `[]`.
Removing it left an amount-less tile and cost another permanent patch to the
minified bundle, which any frontend rebuild silently drops.

Everything else — layout, styles, copy, the 111 widgets — is untouched.

### Endpoints still present in the bundle

The bundle still contains:

- `https://api.web3forms.com/submit` with the original author's form access key
  `e29260a2-…` and address `ibnnumon@gmail.com` (used by the in-app feedback form);
- `https://lumabar.xyz/api/report-upload` + `https://vercel.com/api/blob/` for
  feedback attachments.

Those calls are only reached from the feedback/attachment UI. Removing them
would mean rewriting unrelated literals throughout the minified bundle, so they
are documented here rather than silently shipped.

## 5. Settings storage

`%LOCALAPPDATA%\lumabar\settings.dat` is DPAPI-protected (`LMB1` magic) for the
current user. A legacy `settings.json` is migrated and deleted on first run.
`CryptProtectData` is used here to protect **this app's own** secrets, which is
the opposite direction of the original's credential harvesting.

## 6. Build and verify

```bash
cd lumabar-clone/src-tauri
python ../scripts/forensics/command_parity.py   # 252/252 commands routed
python ../scripts/forensics/stub_report.py      # 39 declared silent empties, exact
cargo test          # unit + integration tests (no_mocks, bundle_patches, command_parity, stub_budget)
cargo tauri build   # MSI + NSIS installers
```

Forensic gates (no original binary is ever installed or executed):

```bash
python ../scripts/forensics/baseline.py --verify      # 9 artefacts of 1.2.30, by hash
python ../scripts/forensics/msi_matrix.py --verify    # 42/42 installers, by hash
python ../scripts/forensics/design_report.py --check  # CSS delta is only the declared patch
python ../scripts/forensics/settings_matrix.py --verify  # 49 controls x 3 states, hashes
python ../scripts/forensics/widgets_matrix.py --verify   # 110 cards x 3 states, hashes
```

The last two read the live UI: start the clone with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` and run
`--run` first. Evidence PNGs stay outside the repo (`evidencia-ui/`); the CSV
keeps path and SHA-256 for every state.

Reports land in `docs/forense/`: `1.2.30/baseline.json` (frozen hashes),
`msi_matrix.csv` (one row per installer), `backend-tricks.md` (which version
carries which capability), `design-1.2.30.md` (asset and stylesheet parity),
`settings-1.2.30.md` (49 controls, store paths and IPC commands) and
`widgets-1.2.30.md` (110 cards, commands and observed empty state).
The matrix needs `7-Zip` and about 46 MB of scratch per installer; pass
`--work-dir` when the system drive is short on space.

`LUMABAR_SELFCHECK=1` makes the app write `%TEMP%\lumabar_selfcheck.log` and keep
running. It reports only values it measures:

- `SELFCHECK` — the dock's node/image/text counts, so a CSP failure is visible;
- `PAYLOAD` — the raw JSON every widget receives (`system_temps`, `get_audio_state`,
  `get_media_state`, `wifi_networks`, `get_current_wallpaper`, `revenue_*`, …);
- `GALLERY` — one row per card in the widget catalog, read from the card's own
  `[data-tone-scope]` node. A card that never mounted shows as a placeholder.

Last run: 12 groups, **111/111 cards mounted, 0 placeholders, 0 uncaught errors**.
Without the variable the code does nothing.

The installers and the executable are **unsigned**, so SmartScreen will warn.

## 7. Layout

```text
lumabar-clone/
├── dist/                  # original frontend + remaining edits (§4)
└── src-tauri/
    ├── src/
    │   ├── audio.rs       # Core Audio endpoint volume/mute
    │   ├── media.rs       # GSMTC session + media keys
    │   ├── voice.rs       # winmm microphone capture
    │   ├── network.rs     # Wi-Fi / Ethernet / Bluetooth
    │   ├── commands.rs    # IPC dispatcher (252 commands)
    │   ├── oauth.rs       # Google loopback OAuth, token exchange and refresh
    │   ├── gmail.rs       # Gmail session, unread/list, starred tab
    │   ├── outlook.rs     # Microsoft device-code OAuth, unread/list, Flagged tab
    │   ├── search_console.rs # sites, analytics and URL inspection
    │   ├── win32.rs       # window management, icons, DWM, click-through
    │   ├── secret.rs      # DPAPI for this app's settings
    │   └── ...
    ├── tests/no_mocks.rs  # policy enforcement
    └── tauri.conf.json    # CSP enabled
```

## 8. Scope and caveats

- No Rust source exists for the original; the backend is a reconstruction, not a
  decompilation. Behaviour is matched where the evidence allows.
- Runtime verification covered the dock (431 nodes) and every card in the widget
  gallery (111/111 mounted, 0 uncaught errors) in debug and release, plus the raw
  IPC payloads and the temperature widget. GDI captures of the transparent
  windows were discarded because they showed the desktop behind them; no valid
  before/after screenshots exist.
- **AppBar/multi-monitor is not at parity.** The native `ABM_NEW`,
  `ABM_QUERYPOS`, `ABM_SETPOS` and `ABM_REMOVE` path, per-monitor satellite
  recreation, auto-hide peek and fullscreen removal are implemented and their
  geometry is unit-tested. The verification machine exposes only one monitor
  (`\\.\DISPLAY1`, 1536x864), so two-monitor reservation and shell-level
  behavior were not observed. The live taskbar tests remain ignored on purpose.
- **OAuth is not at parity either.** The loopback/device-code flows, token
  exchange/refresh, DPAPI storage and the frontend payload shapes are implemented
  and unit-tested, but no real Google or Microsoft account was connected in this
  build. Gmail and Search Console need the user's Google desktop client; Outlook
  needs the Azure public client and tenant described above. Do not treat a
  successful compile/test as proof of a live provider flow.
- **OCR, calendar feeds, UWP catalog, external brightness, the file watcher and
  window attention are compiled and unit-tested, not exercised against a live
  second monitor, a signed-in feed, an OCR language pack or an app that flashes
  its taskbar button in this session.** The calendar parser has fixture tests
  for folding, dates and weekly recurrence; OCR rejects a missing file before
  COM starts; the capture test verifies that the clipboard write succeeds.
- The eight `widget:<id>` popovers render the gallery component at their tile
  size. 1.2.30 computes fixed sizes natively (`tT`), and `bundle_patches.rs`
  checks that table; the patch script does not rewrite it.
- Rebuilding after editing `dist/` needs `cargo clean -p lumabar` (or a real
  recompile of `lib.rs`): `tauri::generate_context!` embeds the assets during
  rustc, and cargo does not track `dist/` as an input, so a plain `cargo build`
  can ship the previous bundle.
- `input_language_state` is real (Win32 keyboard layouts). The dock tile shows
  the layout's ISO 639-2 code at boot; it used to print `–` because the payload
  lacked the `code` field the tile renders (`e?.code ?? '-'`), not because of
  the store. `layout` comes from the layout's `Layout Text` registry value and
  `sharesLanguage` is true when two installed layouts share a language.
- Remaining limitations, all reported explicitly rather than fabricated:
  `set_radio_state` (needs administrator rights; Wi-Fi/Bluetooth state is
  readable but not switchable), `nightlight`/`hotspot` toggles (no stable
  public API), `screen_time_set_sites` (only foreground apps are measured, not
  browser URLs), the remote revenue/service/social/X/DataFast providers
  (they need the user's own API keys or OAuth client), and `tray_icons`
  on Windows 11 builds that draw the tray as a XAML island (`SystemTray_Main`,
  measured on 10.0.26300): there is no `ToolbarWindow32` to read, so the tray
  row stays empty instead of showing invented icons. The classic reader in
  `tray_bar.rs` still covers Windows 10 and classic-taskbar builds.
- Global hotkeys are limited to combinations LumaBar can own. `RegisterHotKey`
  registers `Alt+T` and `Alt+Space`; if another app already owns one, that
  binding returns its own `error` and the others stay active. `Win+T` and
  `Win+1…0` are reserved by Explorer and `win_shortcut`/`dock_keys_ready`
  return `supported:false` instead of installing the original's global
  keyboard hook.
- USB eject is offered only for volumes Windows reports as removable. It
  flushes and sends `IOCTL_STORAGE_EJECT_MEDIA` to the first such volume; with
  no removable drive the toggle is absent, and with open files the command
  returns the Windows error instead of claiming success. USB hard disks that
  Windows classifies as fixed are not listed.
- Account integrations (Gmail, Outlook, X, Search Console, Linear, Supabase,
  revenue providers) need the user's own OAuth credentials. Until connected
  they return `not_configured` and never sample figures.
  - **Gmail**: create a Google Cloud project, enable the Gmail API, configure
    an External/Testing OAuth consent screen and a **Desktop app** client. Paste
    the client ID and secret in Settings > Gmail. Sign-in uses a dynamic
    loopback (`127.0.0.1`), and tokens are DPAPI-protected in this app's
    `settings.dat`; the client secret is never sent back to the frontend.
  - **Search Console**: in the same Google Cloud project enable the Search
    Console API and create a Desktop app client. Paste its client ID and secret
    in Settings > Search Console. Scope: `webmasters.readonly`.
  - **Outlook**: register an Azure application as a public client with
    delegated `Mail.Read` and `offline_access`, then set
    `LUMABAR_OUTLOOK_CLIENT_ID` (or `OUTLOOK_CLIENT_ID`) and
    `LUMABAR_OUTLOOK_TENANT`. Sign-in uses the device-code flow; no client
    secret is stored or required.
- `storage_top_items`/`storage_scan_cached` now scan the drive for real, but
  under a six-second budget. A very large or busy drive can report
  `truncated: true`; the widget labels that as a partial scan instead of
  presenting incomplete sizes as complete.
- `focus_*` and `history_*` persist measured sessions and points in
  `journal.json`. `recycle_paths` moves dropped files to the Recycle Bin with
  `SHFileOperationW` + `FOF_ALLOWUNDO`; it returns `null` if the shell aborts,
  so the drop animation never claims a failed delete.
- `input_language_watch` is a no-op because the backend polls the active layout
  and emits `input-language-changed` itself.
- Taskbar badges come from the taskbar's own UI Automation peers. On this
  Windows 11 build the peers expose names and `Appid:` ids but `hwnd=0`; the
  reader resolves them by process AUMID, executable path, visible label and
  finally process name. Names such as `3 ventanas en ejecución` and
  `Google Chrome (2)` are window counts and are explicitly rejected. With no
  active badge the command returns `[]`; it never invents a count. Jump lists
  only expose the automatic Recent/Frequent categories, not user-pinned items.
- WhatsApp state is read from the running WhatsApp window. `atMs` is
  reconstructed from the clock the chat list shows; a chat item without a
  visible clock is omitted instead of receiving a made-up timestamp. WhatsApp
  was not running on the verification machine, so the (explicit) closed state
  and the parsers were tested, not a live chat tree.
- DWM window previews are composed onto the popover HWND; `popover_show` now
  clears them unless the panel is `appWindows`, which is what left a solid tile
  floating over the settings panel.

- Gallery cards for providers that are not connected still show the bundle's own
  preview samples (`$12k` Polar, `$3.1k` Stripe, `12K followers`, some AI usage
  percentages). They come from the frontend registry, not from the backend: the
  matching commands return `[]` or `status: "not_configured"`.
- Redistributing the original frontend bundle is a copyright decision for the
  repository owner, not something this code changes.

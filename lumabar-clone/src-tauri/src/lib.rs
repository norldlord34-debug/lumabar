pub mod ai_usage;
pub mod audio;
pub mod calendar;
pub mod claude_local;
pub mod commands;
pub mod crypto;
pub mod file_index;
pub mod forex;
pub mod github;
pub mod gmail;
pub mod hotkeys;
pub mod journal;
pub mod jump_list;
pub mod leetcode;
pub mod media;
pub mod network;
pub mod oauth;
pub mod ocr;
pub mod official_data;
pub mod opencode;
pub mod outlook;
pub mod overlay;
pub mod radios;
pub mod satellite;
pub mod screen_time;
pub mod search_console;
pub mod secret;
pub mod settings;
pub mod signals;
pub mod stocks;
pub mod storage_scan;
pub mod sysinfo_monitor;
pub mod system;
pub mod taskbar_badges;
pub mod tray;
pub mod tray_bar;
pub mod uia;
pub mod unsplash;
pub mod voice;
pub mod weather;
pub mod whatsapp;
pub mod win32;

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

/// Tracks whether the shared popover actually acquired focus. The official
/// 1.2.31 dismisses it on click-away; hiding on a focus-loss before the first
/// focus would close the panel during its initial `show()`.
static POPOVER_HAD_FOCUS: AtomicBool = AtomicBool::new(false);

/// One glass capture at a time. `capture_glass_frame` runs on a worker thread
/// because a GDI screen copy can stall for tens of seconds when a
/// hardware-accelerated fullscreen app is in front, and that stall must never
/// freeze the dock's UI thread. Requests that arrive while one is in flight get
/// the 8-byte "no frame" reply so the page keeps its previous texture.
static GLASS_CAPTURE_BUSY: AtomicBool = AtomicBool::new(false);

/// Runtime diagnostic, inert unless `LUMABAR_SELFCHECK` is set.
///
/// It reports three things that are measured, not inferred:
/// - the dock's rendered DOM (the CSP cannot blank the webview);
/// - the raw IPC payloads the widgets receive;
/// - every card in the widget gallery, read from the card's own
///   `[data-tone-scope]` node (a placeholder means the widget never mounted).
fn maybe_run_selfcheck(app: tauri::AppHandle) {
    let mode = match std::env::var("LUMABAR_SELFCHECK") {
        Ok(value) => value,
        Err(_) => return,
    };

    // Write a marker immediately, before the 6 s webview warm-up. A previous
    // run that was closed early left no file at all, which made the absence of
    // a log indistinguishable from a self-check that never started.
    {
        use std::io::Write;
        let path = std::env::temp_dir().join("lumabar_selfcheck.log");
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(
                file,
                "SELFCHECK bootstrap mode={} version={} pid={} log={}",
                mode,
                env!("CARGO_PKG_VERSION"),
                std::process::id(),
                path.display()
            );
        }
    }

    /// `LUMABAR_SELFCHECK=capture`: open a set of widgets, save a PNG of the
    /// popover window and report the size it actually got. Diagnostic only.
    fn capture_sweep(app: &tauri::AppHandle) {
        use std::time::Duration;

        // The webview bridge is not ready the instant the window appears; the
        // first eval would be dropped and the first target would never open.
        std::thread::sleep(Duration::from_secs(4));

        if let Some(main) = app.get_webview_window("main") {
            let _ = main.eval(
                "window.__TAURI_INTERNALS__.invoke('selfcheck_report', {msg: 'MAIN dpr=' + devicePixelRatio + ' inner=' + innerWidth + 'x' + innerHeight + ' outer=' + outerWidth + 'x' + outerHeight}).catch(() => {});",
            );
        }

        let dir = std::env::temp_dir().join("lumabar_caps");
        let _ = std::fs::create_dir_all(&dir);
        let targets: [(&str, f64, f64); 16] = [
            ("widget:tray", 400.0, 460.0),
            ("widget:calendar", 780.0, 530.0),
            ("widget:media", 300.0, 176.0),
            ("widget:weather", 126.0, 64.0),
            ("widget:gmail", 180.0, 88.0),
            ("widget:currency", 236.0, 88.0),
            ("widget:githubActivity", 170.0, 88.0),
            ("widget:aiLimits", 400.0, 520.0),
            ("widget:crypto", 380.0, 360.0),
            ("widget:toggles", 100.0, 64.0),
            ("widget:inputLanguage", 400.0, 460.0),
            ("widget:brightness", 236.0, 88.0),
            ("widget:theme", 64.0, 64.0),
            ("appWindows", 660.0, 190.0),
            ("settings", 720.0, 520.0),
            ("menu", 260.0, 320.0),
        ];

        for (kind, w, h) in targets {
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.eval(&format!(
                    "window.__TAURI_INTERNALS__.invoke('popover_show', {{kind:'{kind}', left: 240, barBase: 76, barAtTop: false, width: {w}, height: {h}, gap: 8, margin: 14, focus: false}}).catch(() => {{}});",
                    kind = kind,
                    w = w,
                    h = h
                ));
            }
            std::thread::sleep(Duration::from_millis(2300));

            if let Some(pop) = app.get_webview_window("popover") {
                let _ = pop.eval(&format!(
                    "(() => {{ const t = document.body.innerText || ''; window.__TAURI_INTERNALS__.invoke('selfcheck_report', {{ msg: 'CAPS {kind} inner=' + innerWidth + 'x' + innerHeight + ' dpr=' + devicePixelRatio + ' visibleText=' + t.replace(/\\s+/g, ' ').trim().length }}).catch(() => {{}}); }})()",
                    kind = kind
                ));
                let _ = pop.eval(
                    &("(() => { const h = document.querySelector('[data-fixed-widget]'); let a = 1e9, b = 1e9, c = -1e9, d = -1e9; if (h) for (const e of h.querySelectorAll('*')) { const r = e.getBoundingClientRect(); if (r.width || r.height) { a = Math.min(a, r.left); b = Math.min(b, r.top); c = Math.max(c, r.right); d = Math.max(d, r.bottom); } } window.__TAURI_INTERNALS__.invoke('selfcheck_report', { msg: 'TILE ".to_string()
                        + kind
                        + " ' + (c > a ? Math.round(c - a) + 'x' + Math.round(d - b) : 'none') + (h ? ' need=' + h.scrollWidth + 'x' + h.scrollHeight : '') }).catch(() => {}); })()"),
                );

                if let (Ok(pos), Ok(size)) = (pop.outer_position(), pop.outer_size()) {
                    if let Some(png) = win32::capture_screen_area(
                        pos.x,
                        pos.y,
                        size.width as i32,
                        size.height as i32,
                    ) {
                        let name = kind.replace(':', "_");
                        let _ = std::fs::write(dir.join(format!("{}.png", name)), png);
                    }
                    if let Some(main) = app.get_webview_window("main") {
                        let msg = format!(
                            "CAPS {} window={}x{} at {},{}",
                            kind, size.width, size.height, pos.x, pos.y
                        );
                        let _ = main.eval(&format!(
                            "window.__TAURI_INTERNALS__.invoke('selfcheck_report', {{ msg: '{}' }}).catch(() => {{}});",
                            msg
                        ));
                    }
                }
            }
        }
        // The gallery itself: open the menu, click "Widgets", capture the result.
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.eval(
                "window.__TAURI_INTERNALS__.invoke('popover_show', {kind:'center', left: 240, barBase: 76, barAtTop: false, width: 1080, height: 620, gap: 8, margin: 14, focus: false}).catch(() => {});",
            );
        }
        std::thread::sleep(Duration::from_millis(1200));
        if let Some(pop) = app.get_webview_window("popover") {
            let _ = pop.eval(
                "(() => { const b = [...document.querySelectorAll('button,[role=\"menuitem\"],a,div')].find(el => (el.innerText || '').trim().startsWith('Widgets')); if (b) b.click(); })()",
            );
        }
        std::thread::sleep(Duration::from_millis(4500));

        if let Some(pop) = app.get_webview_window("popover") {
            let _ = pop.eval(
                "(() => { const t = document.body.innerText || ''; window.__TAURI_INTERNALS__.invoke('selfcheck_report', { msg: 'CAPS gallery inner=' + innerWidth + 'x' + innerHeight + ' dpr=' + devicePixelRatio + ' visibleText=' + t.replace(/\\s+/g, ' ').trim().length }).catch(() => {}); })()",
            );
            if let (Ok(pos), Ok(size)) = (pop.outer_position(), pop.outer_size()) {
                if let Some(png) =
                    win32::capture_screen_area(pos.x, pos.y, size.width as i32, size.height as i32)
                {
                    let _ = std::fs::write(dir.join("gallery.png"), png);
                }
                if let Some(main) = app.get_webview_window("main") {
                    let msg = format!(
                        "CAPS gallery window={}x{} at {},{}",
                        size.width, size.height, pos.x, pos.y
                    );
                    let _ = main.eval(&format!(
                        "window.__TAURI_INTERNALS__.invoke('selfcheck_report', {{ msg: '{}' }}).catch(() => {{}});",
                        msg
                    ));
                }
            }
        }
    }

    /// `LUMABAR_SELFCHECK=all`: open every gallery widget as a popover, one by one,
    /// and report what it rendered. Diagnostic only.
    fn all_widgets_sweep(app: &tauri::AppHandle) {
        use std::time::Duration;

        const IDS: [&str; 111] = [
            "clock",
            "flipClock",
            "clocks",
            "weekStrip",
            "worldTime",
            "today",
            "date",
            "dayNumber",
            "analogMinimal",
            "segmentClock",
            "clockWeather",
            "dayProgress",
            "monthProgress",
            "yearProgress",
            "dayTimeline",
            "screenTime",
            "pomodoro",
            "timer",
            "stopwatch",
            "todos",
            "notes",
            "calendar",
            "gmail",
            "whatsapp",
            "battery",
            "batteryRing",
            "batteryCore",
            "batteryDots",
            "batteryGauge",
            "deviceBatteries",
            "tray",
            "inputLanguage",
            "toggles",
            "brightness",
            "theme",
            "showDesktop",
            "notifications",
            "keyboard",
            "dnd",
            "cpuChart",
            "ramChart",
            "topCpu",
            "topRam",
            "temps",
            "networkChart",
            "wallpaperGallery",
            "apps",
            "recent",
            "trash",
            "search",
            "storage",
            "screenshotCapture",
            "media",
            "audio",
            "micControl",
            "nowPlaying",
            "nowPlayingMini",
            "nowPlayingBar",
            "githubActivity",
            "githubUnread",
            "githubOverview",
            "leetcodeStats",
            "terminal",
            "supabaseProject",
            "linearIssues",
            "resendEmails",
            "aiLimits",
            "claudeUsage",
            "claudePlan",
            "chatgptUsage",
            "geminiUsage",
            "grokUsage",
            "deepseekUsage",
            "glmUsage",
            "opencodeUsage",
            "opencodePlan",
            "cursorUsage",
            "searchConsole",
            "dataFastChart",
            "plausibleStats",
            "dubClicks",
            "xProfile",
            "socialTikTok",
            "socialYouTube",
            "socialInstagram",
            "crypto",
            "stockChart",
            "stockWatchlist",
            "currency",
            "revenueTotal",
            "revenuePolar",
            "revenuePolarOverview",
            "revenuePolarChart",
            "revenueStripe",
            "revenueStripeChart",
            "revenueDodo",
            "revenueDodoChart",
            "revenueShopify",
            "revenueShopifyChart",
            "revenueLemonSqueezy",
            "revenueLemonSqueezyChart",
            "revenuePaddle",
            "revenuePaddleChart",
            "revenueGumroad",
            "revenueGumroadChart",
            "weather",
            "weatherDetails",
            "todayForecast",
            "weatherStatus",
            "hourly",
            "sun",
        ];

        std::thread::sleep(Duration::from_secs(4));
        let dir = std::env::temp_dir().join("lumabar_all");
        let _ = std::fs::create_dir_all(&dir);

        for id in IDS {
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.eval(&format!(
                "window.__TAURI_INTERNALS__.invoke('popover_show', {{kind:'widget:{id}', left: 240, barBase: 76, barAtTop: false, width: 400, height: 460, gap: 8, margin: 14, focus: false}}).catch(() => {{}});"
            ));
            }
            std::thread::sleep(Duration::from_millis(1100));

            if let Some(pop) = app.get_webview_window("popover") {
                let _ = pop.eval(&format!(
                "(() => {{ const t = (document.body.innerText || '').replace(/\\s+/g, ' ').trim(); const im = [...document.images].filter(i => i.naturalWidth > 0).length; const cv = document.querySelectorAll('canvas').length; window.__TAURI_INTERNALS__.invoke('selfcheck_report', {{ msg: 'ALL {id}|inner=' + innerWidth + 'x' + innerHeight + '|n=' + t.length + '|img=' + im + '|cv=' + cv + '|' + t.slice(0, 70) }}).catch(() => {{}}); }})()"
            ));
                if let (Ok(pos), Ok(size)) = (pop.outer_position(), pop.outer_size()) {
                    if let Some(png) = win32::capture_screen_area(
                        pos.x,
                        pos.y,
                        size.width as i32,
                        size.height as i32,
                    ) {
                        let _ = std::fs::write(dir.join(format!("{id}.png")), png);
                    }
                }
            }
        }
    }

    std::thread::spawn(move || {
        let report = |window: &tauri::WebviewWindow, tag: &str| {
            let script = format!(
                r#"(() => {{
                    try {{
                        const root = document.getElementById('root');
                        const stats = {{
                            tag: '{tag}',
                            rootChildren: root ? root.childElementCount : -1,
                            nodes: root ? root.querySelectorAll('*').length : -1,
                            images: document.images.length,
                            text: (document.body.innerText || '').replace(/\s+/g, ' ').slice(0, 700)
                        }};
                        window.__TAURI_INTERNALS__.invoke('selfcheck_report', {{ msg: 'SELFCHECK ' + JSON.stringify(stats) }}).catch(() => {{}});
                    }} catch (err) {{
                        window.__TAURI_INTERNALS__.invoke('selfcheck_report', {{ msg: 'SELFCHECK {tag} ERROR ' + err }}).catch(() => {{}});
                    }}
                }})()"#,
                tag = tag
            );
            let _ = window.eval(&script);
        };

        std::thread::sleep(std::time::Duration::from_secs(6));

        if std::env::var("LUMABAR_SELFCHECK").as_deref() == Ok("capture") {
            capture_sweep(&app);
            // Diagnostic runs must exit through Tauri, not be killed: the
            // TaskbarGuard restores Explorer on the normal event-loop exit.
            app.exit(0);
            return;
        }
        if std::env::var("LUMABAR_SELFCHECK").as_deref() == Ok("all") {
            all_widgets_sweep(&app);
            app.exit(0);
            return;
        }

        if let Some(main) = app.get_webview_window("main") {
            report(&main, "main");

            let _ = main.eval(
                r#"(async () => {
                    const cmds = ['system_temps', 'get_system_stats', 'get_audio_state',
                                  'get_media_state', 'wifi_networks', 'get_current_wallpaper',
                                  'revenue_status', 'revenue_snapshot', 'net_status',
                                  'list_windows', 'input_language_state', 'get_brightness',
                                  'list_audio_outputs', 'list_audio_sessions', 'mic_state',
                                  'get_autostart', 'energy_saver_is_on', 'system_uses_12h',
                                  'get_sound_settings'];
                    for (const cmd of cmds) {
                        try {
                            const res = await window.__TAURI_INTERNALS__.invoke(cmd, {});
                            const text = JSON.stringify(res);
                            window.__TAURI_INTERNALS__.invoke('selfcheck_report', {
                                msg: 'PAYLOAD ' + cmd + ' = ' + (text && text.length > 420 ? text.slice(0, 420) + '...' : text)
                            }).catch(() => {});
                        } catch (err) {
                            window.__TAURI_INTERNALS__.invoke('selfcheck_report', {
                                msg: 'PAYLOAD ' + cmd + ' THREW ' + err
                            }).catch(() => {});
                        }
                    }
                    try {
                        const wifi = await window.__TAURI_INTERNALS__.invoke('wifi_connect', {
                            id: 'unit-test-unsaved-network', password: null
                        });
                        window.__TAURI_INTERNALS__.invoke('selfcheck_report', {
                            msg: 'PAYLOAD wifi_connect = ' + JSON.stringify(wifi)
                        }).catch(() => {});
                        // Non-destructive: write the current volume back, then
                        // toggle mute twice so the user's audio ends unchanged.
                        const before = await window.__TAURI_INTERNALS__.invoke('get_audio_state', {});
                        const vol = await window.__TAURI_INTERNALS__.invoke('set_volume', {
                            volumePercent: before && typeof before.volumePercent === 'number' ? before.volumePercent : 50
                        });
                        window.__TAURI_INTERNALS__.invoke('selfcheck_report', {
                            msg: 'PAYLOAD set_volume = ' + JSON.stringify(vol)
                        }).catch(() => {});
                        const mute = await window.__TAURI_INTERNALS__.invoke('toggle_mute', {});
                        const mute2 = await window.__TAURI_INTERNALS__.invoke('toggle_mute', {});
                        window.__TAURI_INTERNALS__.invoke('selfcheck_report', {
                            msg: 'PAYLOAD toggle_mute = ' + JSON.stringify(mute) + ' then ' + JSON.stringify(mute2)
                        }).catch(() => {});
                    } catch (err) {
                        window.__TAURI_INTERNALS__.invoke('selfcheck_report', {
                            msg: 'PAYLOAD interaction THREW ' + err
                        }).catch(() => {});
                    }
                })()"#,
            );
        }

        std::thread::sleep(std::time::Duration::from_millis(1500));

        // The gallery is the only surface that mounts all 110 widgets. Open it
        // through the same menu item a user clicks.
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.eval(
                r#"window.__TAURI_INTERNALS__.invoke('popover_hide').catch(() => {}).then(() => {
                    window.__TAURI_INTERNALS__.invoke('popover_show', {
                        kind: 'center', left: 0, barBase: 76, barAtTop: false,
                        width: 1080, height: 620, gap: 8, margin: 14, focus: false
                    }).catch(() => {});
                });"#,
            );
        }

        // Wait for the popover window and for its page to install the IPC bridge.
        let mut popover = None;
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            popover = app.get_webview_window("popover");
            if popover.is_some() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1500));

        if let Some(popover) = popover {
            let _ = popover.eval(
                r#"(async () => {
                    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
                    const inv = (msg) => window.__TAURI_INTERNALS__.invoke('selfcheck_report', { msg }).catch(() => {});
                    try {
                        inv('GALLERY stage=start');
                        window.__errs = [];
                        window.addEventListener('error', (e) => window.__errs.push(String(e.message || e.error)));
                        window.addEventListener('unhandledrejection', (e) => window.__errs.push('rejection: ' + String(e.reason)));

                        window.__ipc = {};
                        const rawInvoke = window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
                        window.__TAURI_INTERNALS__.invoke = function (cmd, args, opts) {
                            if (cmd !== 'selfcheck_report') {
                                const g = window.__grp || 'boot';
                                (window.__ipc[g] = window.__ipc[g] || []).includes(cmd) || window.__ipc[g].push(cmd);
                            }
                            return rawInvoke(cmd, args, opts);
                        };

                        let dlg = document.querySelector('[role="dialog"][aria-label="Widgets"]');
                        if (!dlg) {
                            const findItem = () => [...document.querySelectorAll('button,[role="menuitem"],a,div')]
                                .find((el) => (el.innerText || '').trim().startsWith('Widgets'));
                            let item = null;
                            for (let i = 0; i < 12 && !item; i++) {
                                item = findItem();
                                if (!item) await sleep(200);
                            }
                            if (!item) {
                                inv('GALLERY not-found ' + (document.body.innerText || '').replace(/\s+/g, ' ').slice(0, 120));
                                return;
                            }
                            item.click();
                            for (let i = 0; i < 20 && !dlg; i++) {
                                await sleep(250);
                                dlg = document.querySelector('[role="dialog"][aria-label="Widgets"]');
                            }
                        }
                        if (!dlg) { inv('GALLERY not-opened'); return; }
                        await sleep(700);

                        const sections = [...dlg.querySelectorAll('section[data-group]')];
                        const rows = [];
                        for (const sec of sections) {
                            window.__grp = sec.dataset.group || '?';
                            sec.scrollIntoView({ block: 'start' });
                            await sleep(320);
                            const grid = sec.querySelector('div.flex.flex-wrap');
                            const tiles = grid ? [...grid.children] : [];
                            for (const tile of tiles) {
                                const scope = tile.querySelector('[data-tone-scope]');
                                const placeholder = scope
                                    ? !!scope.querySelector(':scope > span[aria-hidden]')
                                    : true;
                                const text = (tile.innerText || '').replace(/\s+/g, ' ').trim();
                                const nodes = scope ? scope.querySelectorAll('*').length : 0;
                                const imgs = scope ? [...scope.querySelectorAll('img')].filter((i) => i.naturalWidth > 0).length : 0;
                                const cv = scope ? scope.querySelectorAll('canvas').length : 0;
                                const SAMPLE = /\$\s?\d+(\.\d+)?k|\d+(\.\d+)?K followers|\$3\.1k|\$12k/i;
                                const sm = SAMPLE.test(text);
                                rows.push({
                                    group: sec.dataset.group || '?',
                                    name: text.slice(-34),
                                    ph: placeholder,
                                    nodes,
                                    text: text.slice(0, 40),
                                });
                                inv('CARD ' + (placeholder ? '!' : '+') + (sec.dataset.group || '?') + '|' + text.slice(-30) + '|n=' + nodes + '|img=' + imgs + '|cv=' + cv + '|sm=' + (sm ? 1 : 0) + '|' + text.slice(0, 70));
                            }
                            inv('IPC ' + (window.__grp || '?') + ' ' + (window.__ipc[window.__grp] || []).join(','));
                        }

                        const S = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a || {});
                        try {
                            const b0 = await S('get_brightness');
                            if (b0 === null) {
                                inv('SETTINGS brightness UNAVAILABLE (no controllable internal panel)');
                            } else {
                                const bTest = b0 === 100 ? 97 : 100;
                                await S('set_brightness', { percent: bTest });
                                const b1 = await S('get_brightness');
                                await S('set_brightness', { percent: b0 });
                                const b2 = await S('get_brightness');
                                inv('SETTINGS brightness ' + (b1 === bTest && b2 === b0 ? 'PASS' : 'FAIL') + ' ' + b0 + '>' + b1 + '>' + b2);
                            }
                        } catch (e) { inv('SETTINGS brightness ERROR ' + e); }
                        try {
                            const t0 = await S('get_theme_is_light');
                            await S('set_theme_is_light', { isLight: !t0 });
                            const t1 = await S('get_theme_is_light');
                            await S('set_theme_is_light', { isLight: t0 });
                            const t2 = await S('get_theme_is_light');
                            inv('SETTINGS theme ' + (t1 === !t0 && t2 === t0 ? 'PASS' : 'FAIL') + ' ' + t0 + '>' + t1 + '>' + t2);
                        } catch (e) { inv('SETTINGS theme ERROR ' + e); }
                        try {
                            const a0 = await S('get_audio_state');
                            const v0 = a0.volumePercent;
                            const vTest = v0 > 50 ? v0 - 3 : v0 + 3;
                            await S('set_volume', { volumePercent: vTest });
                            const a1 = await S('get_audio_state');
                            await S('set_volume', { volumePercent: v0 });
                            const a2 = await S('get_audio_state');
                            inv('SETTINGS volume ' + (Math.abs(a1.volumePercent - vTest) <= 1 && Math.abs(a2.volumePercent - v0) <= 1 ? 'PASS' : 'FAIL') + ' ' + v0 + '>' + a1.volumePercent + '>' + a2.volumePercent);
                        } catch (e) { inv('SETTINGS volume ERROR ' + e); }
                        try {
                            const m0 = (await S('get_audio_state')).muted;
                            await S('toggle_mute');
                            const m1 = (await S('get_audio_state')).muted;
                            await S('toggle_mute');
                            const m2 = (await S('get_audio_state')).muted;
                            inv('SETTINGS mute ' + (m1 === !m0 && m2 === m0 ? 'PASS' : 'FAIL') + ' ' + m0 + '>' + m1 + '>' + m2);
                        } catch (e) { inv('SETTINGS mute ERROR ' + e); }
                        try {
                            await S('set_autostart', { enabled: true });
                            const au = await S('get_autostart');
                            await S('set_autostart', { enabled: false });
                            inv('SETTINGS autostart ' + (au === true ? 'PASS' : 'STUB') + ' ' + au);
                        } catch (e) { inv('SETTINGS autostart ERROR ' + e); }

                        const ph = rows.filter((r) => r.ph);
                        inv('GALLERY ' + JSON.stringify({
                            groups: sections.length,
                            tiles: rows.length,
                            placeholders: ph.length,
                            placeholderNames: ph.map((r) => r.name).slice(0, 24),
                            minNodes: rows.length ? Math.min(...rows.map((r) => r.nodes)) : 0,
                            rows: rows.map((r) => (r.ph ? '!' : '+') + r.group + '|' + r.name),
                            errs: (window.__errs || []).slice(0, 4),
                        }));
                    } catch (err) {
                        inv('GALLERY threw ' + err);
                    }
                })()"#,
            );
        }
        std::thread::sleep(std::time::Duration::from_secs(10));
    });
}

/// Ask the (hidden) popover webview for its real `devicePixelRatio` so the first
/// popover is sized correctly instead of after the fact.
pub fn report_popover_scale(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            if let Some(popover) = app.get_webview_window("popover") {
                let _ = popover.eval(
                    "window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke('popover_scale', { value: devicePixelRatio }).catch(() => {});",
                );
                return;
            }
        }
    });
}

pub fn configure_transparent_window(win: &tauri::WebviewWindow) {
    let _ = win.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = win.hwnd() {
        win32::setup_dock_window_chrome(hwnd.0 as win32::HWND);
        // Excluded from capture by default: the glass captures what is behind
        // the dock, so the dock must not appear in that capture (and the
        // original keeps itself out of screen recordings by default too).
        win32::set_capture_exclusion(hwnd.0 as win32::HWND, !win32::capture_allowed());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::HiDpi::{
            SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        // Do not force one global DPR: each dock needs the native DPR of the
        // monitor it lives on. A stale forced factor would defeat the
        // per-monitor WebView zoom applied below.
        if let Ok(args) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {
            let cleaned = args
                .split_whitespace()
                .filter(|arg| !arg.starts_with("--force-device-scale-factor"))
                .collect::<Vec<_>>()
                .join(" ");
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", cleaned);
        }
    }

    // While lumabar runs it owns the shell's taskbar. This guard restores it
    // on every return from `run`, including an early failed startup.
    let _taskbar_guard = win32::TaskbarGuard;

    tauri::Builder::default()
        // The frontend dock already listens for `dock-drop`; bridge Tauri's
        // native Explorer/desktop drag events into that contract. Positions
        // stay in physical pixels, which the dock converts with devicePixelRatio.
        .on_window_event(|window, event| {
            let label = window.label();
            if label == "popover" {
                match event {
                    tauri::WindowEvent::Focused(true) => {
                        POPOVER_HAD_FOCUS.store(true, Ordering::SeqCst);
                    }
                    tauri::WindowEvent::Focused(false) => {
                        if POPOVER_HAD_FOCUS.swap(false, Ordering::SeqCst) {
                            let is_capture = commands::POPOVER_STATE
                                .lock()
                                .map(|state| state.kind == "capture")
                                .unwrap_or(false);
                            if !is_capture {
                                win32::clear_all_dwm_thumbnails();
                                let app = window.app_handle();
                                let _ = app.emit_to("popover", "popover-hidden", ());
                                let _ = window.hide();
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let tauri::WindowEvent::Focused(true) = event {
                if label == "main" || label.starts_with("dock-") {
                    satellite::set_active(label);
                    let _ = window.app_handle().emit("active-dock", label);
                }
            }
            if label != "main" && !label.starts_with("dock-") {
                return;
            }
            if let tauri::WindowEvent::DragDrop(drag) = event {
                let payload = match drag {
                    tauri::DragDropEvent::Enter { paths, position } => {
                        let paths: Vec<String> = paths
                            .iter()
                            .map(|path| path.to_string_lossy().to_string())
                            .collect();
                        Some(serde_json::json!({
                            "kind": "enter",
                            "paths": paths,
                            "x": position.x,
                            "y": position.y
                        }))
                    }
                    tauri::DragDropEvent::Over { position } => Some(serde_json::json!({
                        "kind": "over",
                        "paths": [],
                        "x": position.x,
                        "y": position.y
                    })),
                    tauri::DragDropEvent::Drop { paths, position } => {
                        let paths: Vec<String> = paths
                            .iter()
                            .map(|path| path.to_string_lossy().to_string())
                            .collect();
                        Some(serde_json::json!({
                            "kind": "drop",
                            "paths": paths,
                            "x": position.x,
                            "y": position.y
                        }))
                    }
                    tauri::DragDropEvent::Leave => Some(serde_json::json!({
                        "kind": "leave",
                        "paths": [],
                        "x": 0,
                        "y": 0
                    })),
                    _ => None,
                };
                if let Some(payload) = payload {
                    let _ = window.emit("dock-drop", payload);
                }
            }
        })
        .setup(|app| {
            let handle = app.handle();
            #[cfg(target_os = "windows")]
            overlay::set_app_handle(handle.clone());
            hotkeys::start(handle.clone());
            satellite::watch(handle.clone());
            win32::start_attention_watcher(handle.clone());

            if let Some(main_win) = handle.get_webview_window("main") {
                configure_transparent_window(&main_win);

                official_data::init();
                signals::init();
                file_index::init();
                std::thread::spawn(|| loop {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    official_data::sync_dock_monitor();
                });
                if let Ok(Some(monitor)) = main_win.current_monitor() {
                    let screen_size = monitor.size();
                    // Full-width dock whose per-monitor zoom keeps the page at
                    // geometry from the monitor's real DPI; no fixed viewport size.
                    let native = monitor.scale_factor();
                    let zoom = official_data::dock_zoom(native);
                    let (phys_w, phys_h) =
                        official_data::dock_physical_size(screen_size.width, native);
                    let x = monitor.position().x;
                    let y = monitor.position().y + screen_size.height as i32 - phys_h;
                    let _ = main_win.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(
                        phys_w as u32,
                        phys_h as u32,
                    )));
                    let _ = main_win.set_position(tauri::Position::Physical(
                        tauri::PhysicalPosition::new(x, y),
                    ));
                    #[cfg(target_os = "windows")]
                    if let Ok(hwnd) = main_win.hwnd() {
                        win32::sync_dock_appbar(
                            hwnd.0 as win32::HWND,
                            true,
                            win32::DOCK_AT_TOP.load(std::sync::atomic::Ordering::SeqCst),
                        );
                    }
                    // The setup callback runs before WebView2's controller is
                    // ready; that early set_zoom is ignored. Reapply once the
                    // page exists so the first dock also gets its DPR.
                    let window = main_win.clone();
                    std::thread::spawn(move || {
                        // The webview controller becomes ready shortly after
                        // setup; retry once so the first dock gets its DPR even
                        // on a cold WebView2 start.
                        for delay in [700u64, 1600] {
                            std::thread::sleep(std::time::Duration::from_millis(delay));
                            let _ = window.set_zoom(zoom);
                        }
                    });
                }
            }

            // Restore per-screen docks after the main window is registered.
            {
                let app = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    satellite::sync(&app);
                });
            }

            if let Some(popover) = handle.get_webview_window("popover") {
                configure_transparent_window(&popover);
                // The dock's per-monitor zoom must not resize the panels: keep
                // the original 107% page zoom for them.
                let _ = popover.set_zoom(official_data::POPOVER_ZOOM);
                report_popover_scale(handle.clone());
            }
            if let Some(menu) = handle.get_webview_window("menu") {
                configure_transparent_window(&menu);
                let _ = menu.set_zoom(official_data::POPOVER_ZOOM);
            }

            // The dock tile subscribes to this event; without an initial
            // emission it shows "–" until its popover is opened once.
            {
                let emitter = handle.clone();
                std::thread::spawn(move || {
                    let mut last = String::new();
                    loop {
                        let state = win32::input_language_state();
                        let current = state["current"].as_str().unwrap_or("").to_string();
                        if current != last {
                            last = current;
                            let _ = emitter.emit("input-language-changed", state);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                    }
                });
            }

            // Real change notifications for the dock's sound, microphone and
            // energy-saver tiles. Without these events the frontend only
            // refreshes when its popover happens to poll.
            {
                let emitter = handle.clone();
                std::thread::spawn(move || {
                    use std::time::Duration;

                    let mut last_audio = String::new();
                    let mut last_mic: Option<Option<bool>> = None;
                    let mut last_energy: Option<bool> = None;
                    let mut last_devices = String::new();
                    let mut tick: u32 = 0;

                    loop {
                        let audio = media::get_audio_state();
                        let signature = format!(
                            "{}:{}:{}",
                            audio["available"], audio["volumePercent"], audio["muted"]
                        );
                        if signature != last_audio {
                            last_audio = signature;
                            let _ = emitter.emit("audio-changed", audio);
                        }

                        let mic = media::mic_state();
                        let mic_value = mic.as_bool();
                        if last_mic != Some(mic_value) {
                            last_mic = Some(mic_value);
                            let _ = emitter.emit("mic-changed", mic);
                        }

                        let energy = system::energy_saver_active();
                        if energy.is_some() && energy != last_energy {
                            last_energy = energy;
                            let _ = emitter.emit("energy-saver-changed", energy.unwrap_or(false));
                        }

                        // Device enumeration opens property stores, so it runs
                        // half as often as the volume/mute reading.
                        if tick % 2 == 0 {
                            let devices = audio::list_output_devices();
                            let signature = devices
                                .iter()
                                .map(|device| {
                                    format!(
                                        "{}|{}|{}",
                                        device["id"].as_str().unwrap_or(""),
                                        device["name"].as_str().unwrap_or(""),
                                        device["isDefault"].as_bool().unwrap_or(false)
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(";");
                            if signature != last_devices {
                                last_devices = signature;
                                let _ =
                                    emitter.emit("audio-devices-changed", serde_json::Value::Null);
                            }
                        }

                        tick = tick.wrapping_add(1);
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                });
            }

            // Media session changes (title, playback status, source app) drive
            // the dock's Now Playing tile and its popover. Without this event
            // they only refresh when a popover happens to poll.
            {
                let emitter = handle.clone();
                std::thread::spawn(move || {
                    use std::time::Duration;

                    let mut last = String::new();
                    loop {
                        let state = media::get_media_state();
                        let signature = format!(
                            "{}:{}:{}:{}",
                            state["sessionActive"],
                            state["playbackStatus"],
                            state["title"],
                            state["sourceApp"]
                        );
                        if signature != last {
                            last = signature;
                            let _ = emitter.emit("media://state", state);
                        }
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                });
            }

            // Screen Time: one sample per second of the foreground executable,
            // skipped after five minutes without keyboard or mouse input.
            std::thread::spawn(move || {
                use std::time::Duration;

                let mut ticks: u32 = 0;
                loop {
                    if win32::idle_seconds() < 300 {
                        if let Some((app, path, title)) = win32::foreground_app_details() {
                            screen_time::record(&app, &path);
                            screen_time::record_title(&app, &title);
                        }
                    }
                    ticks = ticks.wrapping_add(1);
                    if ticks % 60 == 0 {
                        screen_time::flush();
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            });

            // The original owns the Windows taskbar while it runs: hidden by
            // default, or auto-hiding if that is the saved choice. The shell
            // state is restored on exit.
            {
                let mode = settings::load_settings()
                    .taskbar_mode
                    .unwrap_or_else(|| "hidden".to_string());
                win32::apply_taskbar_mode(mode != "autoHide");
            }

            // Fullscreen step-aside + live glass. The dock reports its own
            // cover state to the frontend (`dock-covered`) and emits
            // `glass-backdrop-dirty` whenever the desktop behind it changes,
            // which wakes the glass capture without polling.
            {
                let emitter = handle.clone();
                std::thread::spawn(move || {
                    let mut covered_last: Option<bool> = None;
                    let mut hidden_for_fullscreen = false;
                    let mut signature: Option<Vec<u8>> = None;
                    loop {
                        if let Some(main_win) = emitter.get_webview_window("main") {
                            if let Ok(hwnd) = main_win.hwnd() {
                                let hwnd = hwnd.0 as win32::HWND;
                                let covered = win32::foreground_covers_dock(hwnd);
                                if covered_last != Some(covered) {
                                    covered_last = Some(covered);
                                    let _ = emitter.emit("dock-covered", covered);
                                    if covered {
                                        win32::remove_dock_appbar(hwnd);
                                        win32::set_window_visible(hwnd, false);
                                        hidden_for_fullscreen = true;
                                        signature = None;
                                    } else if hidden_for_fullscreen {
                                        win32::set_window_visible(hwnd, true);
                                        win32::sync_dock_appbar(
                                            hwnd,
                                            !win32::DOCK_IS_HIDDEN
                                                .load(std::sync::atomic::Ordering::SeqCst),
                                            win32::DOCK_AT_TOP
                                                .load(std::sync::atomic::Ordering::SeqCst),
                                        );
                                        hidden_for_fullscreen = false;
                                    }
                                }
                                if !covered {
                                    if let Some((x, y, w, h)) = win32::window_rect(hwnd) {
                                        // Watch the transparent headroom, not the bar:
                                        // it shows the real backdrop in both capture
                                        // modes, without the clock (or the dock itself)
                                        // constantly marking it dirty. This is what lets
                                        // "Keep in recordings" keep the glass live.
                                        let scale = main_win.scale_factor().unwrap_or(1.0);
                                        let headroom = (win32::DOCK_HEADROOM
                                            .load(std::sync::atomic::Ordering::SeqCst)
                                            as f64
                                            * scale)
                                            .round()
                                            as i32;
                                        let headroom = headroom.clamp(0, (h - 16).max(0));
                                        let at_top = win32::DOCK_AT_TOP
                                            .load(std::sync::atomic::Ordering::SeqCst);
                                        let (watch_y, watch_h) = if headroom >= 16 {
                                            if at_top {
                                                (y + h - headroom, headroom)
                                            } else {
                                                (y, headroom)
                                            }
                                        } else {
                                            (y, h)
                                        };
                                        if let Some(next) =
                                            win32::backdrop_signature(x, watch_y, w, watch_h)
                                        {
                                            let dirty = signature
                                                .as_ref()
                                                .map(|previous| {
                                                    win32::signature_differs(previous, &next)
                                                })
                                                .unwrap_or(false);
                                            if dirty {
                                                let _ = emitter.emit("glass-backdrop-dirty", true);
                                            }
                                            signature = Some(next);
                                        }
                                    }
                                }
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(700));
                    }
                });
            }

            // Satellites step aside on the monitor that hosts a fullscreen
            // window, exactly like main. The main loop above keeps owning
            // `dock-covered` and the glass signature; satellites only need the
            // native hide/show transition.
            {
                let emitter = handle.clone();
                std::thread::spawn(move || {
                    use std::collections::{HashMap, HashSet};

                    let mut covered: HashMap<String, bool> = HashMap::new();
                    let mut hidden: HashSet<String> = HashSet::new();
                    loop {
                        let docks: Vec<(String, tauri::WebviewWindow)> = emitter
                            .webview_windows()
                            .into_iter()
                            .filter(|(label, _)| label.starts_with("dock-"))
                            .collect();
                        let mut alive: HashSet<String> = HashSet::new();
                        for (label, window) in docks {
                            let Ok(hwnd) = window.hwnd() else { continue };
                            let hwnd = hwnd.0 as win32::HWND;
                            let is_covered = win32::foreground_covers_dock(hwnd);
                            alive.insert(label.clone());
                            if covered.insert(label.clone(), is_covered) == Some(is_covered) {
                                continue;
                            }
                            if is_covered {
                                win32::remove_dock_appbar(hwnd);
                                win32::set_window_visible(hwnd, false);
                                hidden.insert(label);
                            } else if hidden.remove(&label) {
                                win32::set_window_visible(hwnd, true);
                                win32::sync_dock_appbar(
                                    hwnd,
                                    !win32::DOCK_IS_HIDDEN
                                        .load(std::sync::atomic::Ordering::SeqCst),
                                    win32::DOCK_AT_TOP.load(std::sync::atomic::Ordering::SeqCst),
                                );
                            }
                        }
                        covered.retain(|label, _| alive.contains(label));
                        hidden.retain(|label| alive.contains(label));
                        std::thread::sleep(std::time::Duration::from_millis(700));
                    }
                });
            }

            if let Err(err) = tray::init_tray(app) {
                log::warn!("failed to initialize system tray icon: {}", err);
            }

            maybe_run_selfcheck(handle.clone());

            Ok(())
        })
        .invoke_handler(|invoke| {
            let cmd = invoke.message.command();
            if cmd.starts_with("plugin:") {
                return false;
            }

            if cmd == "capture_glass_frame" {
                // The dock passes physical pixels already; the reply is the
                // BGRA frame its WebGL glass shader uploads as a texture.
                let payload = match invoke.message.payload() {
                    tauri::ipc::InvokeBody::Json(v) => v.clone(),
                    tauri::ipc::InvokeBody::Raw(_) => serde_json::Value::Null,
                };
                let field = |name: &str| {
                    payload
                        .get(name)
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        .round() as i32
                };
                // With "Keep in recordings" on, the dock itself must stay in
                // recordings, but the glass must sample the backdrop, not its own
                // pixels. Exclude it only for the duration of this capture, then
                // immediately put the recording affinity back.
                let app = invoke.message.webview().app_handle().clone();
                let dock = app
                    .get_webview_window("main")
                    .and_then(|win| win.hwnd().ok())
                    .map(|hwnd| hwnd.0 as win32::HWND)
                    .unwrap_or(0);
                let x = field("x");
                let y = field("y");
                let width = field("width");
                let height = field("height");
                let resolver = invoke.resolver.clone();
                // A blocked BitBlt here used to freeze every LumaBar window
                // until Windows marked it "Not responding", so the capture is
                // moved off the UI thread and coalesced to one at a time.
                if GLASS_CAPTURE_BUSY.swap(true, Ordering::SeqCst) {
                    resolver.resolve(tauri::ipc::Response::new(vec![0u8; 8]));
                    return true;
                }
                std::thread::spawn(move || {
                    let temporary_exclusion = dock != 0 && !win32::capture_is_excluded();
                    if temporary_exclusion {
                        win32::set_window_capture_affinity(dock, true);
                    }
                    let bytes = win32::capture_glass_frame(x, y, width, height);
                    if temporary_exclusion {
                        win32::set_window_capture_affinity(dock, win32::capture_is_excluded());
                    }
                    resolver.resolve(tauri::ipc::Response::new(bytes));
                    GLASS_CAPTURE_BUSY.store(false, Ordering::SeqCst);
                });
                return true;
            }

            if cmd == "file_thumbnail" {
                let payload = match invoke.message.payload() {
                    tauri::ipc::InvokeBody::Json(v) => v.clone(),
                    tauri::ipc::InvokeBody::Raw(_) => serde_json::Value::Null,
                };
                let bytes = commands::file_thumbnail_png(&payload);
                invoke.resolver.resolve(tauri::ipc::Response::new(bytes));
                return true;
            }

            if cmd == "pick_image_file" {
                let bytes = win32::pick_image_file(0).unwrap_or_default();
                invoke.resolver.resolve(tauri::ipc::Response::new(bytes));
                return true;
            }

            if cmd == "stocks_connect" {
                let payload = match invoke.message.payload() {
                    tauri::ipc::InvokeBody::Json(v) => v.clone(),
                    tauri::ipc::InvokeBody::Raw(_) => serde_json::Value::Null,
                };
                match commands::stocks_connect_command(&payload) {
                    Ok(value) => invoke.resolver.resolve(value),
                    // A rejected promise is what the stocks store turns into its
                    // visible `connectError`; resolving `{connected:false}` was
                    // silently indistinguishable from a successful connect.
                    Err(message) => invoke.resolver.reject(message),
                }
                return true;
            }

            let app = invoke.message.webview().app_handle().clone();
            let payload = match invoke.message.payload() {
                tauri::ipc::InvokeBody::Json(v) => v.clone(),
                tauri::ipc::InvokeBody::Raw(_) => serde_json::Value::Null,
            };

            if commands::is_oauth_command(cmd) {
                // A wait for the browser callback (or a slow provider) must not
                // block Tauri's IPC/main thread: Cancel and repaint stay live.
                let resolver = invoke.resolver.clone();
                let app = app.clone();
                let command = cmd.to_string();
                std::thread::spawn(move || {
                    match commands::handle_command_result(&app, &command, &payload) {
                        Ok(value) => {
                            if command == "gmail_sign_in" {
                                let _ = app.emit("gmail-connected", ());
                            } else if command == "search_console_sign_in" {
                                let _ = app.emit("search-console-changed", ());
                            }
                            resolver.resolve(value)
                        }
                        Err(error) => resolver.reject(error),
                    }
                });
                return true;
            }

            let result = commands::handle_command(&app, cmd, &payload);
            invoke.resolver.resolve(result);
            true
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_, _| {});
}

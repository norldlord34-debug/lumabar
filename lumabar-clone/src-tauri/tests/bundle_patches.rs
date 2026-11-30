//! Guards the edits made to the shipped frontend bundle.
//!
//! `dist/` is generated. Rebuilding the frontend produces a new bundle with no
//! patch, which silently reintroduces the `0 °C` reading on machines without a
//! thermal sensor. This test fails in that case, before an installer is built.

use std::fs;
use std::path::{Path, PathBuf};

/// The bundle path referenced by `dist/index.html` (the hashed Vite entry).
fn bundle() -> (PathBuf, String) {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri has a parent")
        .join("dist");

    let html = fs::read_to_string(dist.join("index.html"))
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", dist.join("index.html").display()));

    let start = html
        .find("assets/")
        .unwrap_or_else(|| panic!("dist/index.html has no assets/ reference"));
    let rest = &html[start..];
    let end = rest
        .find('"')
        .unwrap_or_else(|| panic!("unterminated asset reference in dist/index.html"));
    let relative = &rest[..end];

    let path = dist.join(relative);
    let js = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
    (path, js)
}

/// Body of the temperature formatter, without its name so a rebuild that
/// renames the minified symbol still matches.
const FORMATTER_BODY: &str =
    "return`${Math.round(t===`imperial`?e*9/5+32:e)}°${n?t===`imperial`?`F`:`C`:``}`}";

const NULL_GUARD: &str = "if(e===null||e===void 0)return`–`;";

#[test]
fn temperature_null_patch_survives_a_frontend_rebuild() {
    let (path, js) = bundle();

    let occurrences = js.matches(FORMATTER_BODY).count();
    assert_eq!(
        occurrences,
        1,
        "{}: expected exactly one temperature formatter, found {occurrences}. \
         The frontend bundle changed shape; re-apply the null guard by hand and \
         update this test.",
        path.display()
    );

    let at = js.find(FORMATTER_BODY).expect("body was just found");
    let before = &js[at.saturating_sub(80)..at];
    assert!(
        before.contains(NULL_GUARD),
        "{}: the null-temperature patch is gone. A rebuilt frontend shows 0 °C \
         when a machine exposes no thermal sensor. Re-apply it with \
         `python lumabar-clone/scripts/patch-frontend.py`.",
        path.display()
    );
}

/// Panel widgets are rendered from the popover-safe `Ay` table before the
/// generic gallery fallback. `FF` contains bar tiles, which throw in the
/// popover, so the old `aiLimits && FF[g]` branch must stay out of the bundle.
const WIDGET_FALLBACK: &str = "by.find(e=>e.id===g)";
const PANEL_FALLBACK: &str = "if(g&&Ay[g])return(0,U.jsx)(Ay[g],{});";
const BAR_TILE_FALLBACK: &str = "if(g==='aiLimits'&&FF[g])";

#[test]
fn widget_popover_fallback_survives_a_frontend_rebuild() {
    let (path, js) = bundle();
    assert_eq!(
        js.matches(WIDGET_FALLBACK).count(),
        1,
        "{}: the generic widget-popover fallback is gone. A rebuilt frontend \
         opens an empty panel for widgets without a hand-written case.",
        path.display()
    );
    assert_eq!(
        js.matches(PANEL_FALLBACK).count(),
        1,
        "{}: the popover-safe `Ay` panel fallback is gone. Re-apply it with \
         `python lumabar-clone/scripts/patch-frontend.py`.",
        path.display()
    );
    assert_eq!(
        js.matches(BAR_TILE_FALLBACK).count(),
        0,
        "{}: the bar-only `FF` fallback is back. Those tiles mount outside \
         the bar providers and throw `n is not iterable` in a popover.",
        path.display()
    );
}

/// The glass shader must cover the whole bar. Clipping the outer layer to the
/// union of card paths (the old build) leaves unrefracted gaps between widgets;
/// the reference glass.mp4 shows one continuous slab.
const CONTINUOUS_GLASS: &str = "c+u!==a&&(a=c+u,e.style.clipPath=`inset(0px)`,t.style.clipPath=u)";

#[test]
fn continuous_glass_survives_a_frontend_rebuild() {
    let (path, js) = bundle();
    assert_eq!(
        js.matches(CONTINUOUS_GLASS).count(),
        1,
        "{}: the glass layer is clipped per card again; the dock shows gaps \
         instead of one continuous glass bar. Re-apply it with \
         `python lumabar-clone/scripts/patch-frontend.py`.",
        path.display()
    );
}

/// Actions forced from the widget gallery must render a real control instead
/// of the old empty rounded card. Gmail and the wallpaper gallery have full
/// panels of their own and are routed there instead of a `widget:*` render.
const CONTROL_PANEL_FALLBACK: &str =
    "if(g&&LBWidgetPanels[g])return(0,U.jsx)(LBWidgetPanels[g],{});";
const CONTROL_ROUTE: &str = "if(t===`gmail`||t===`wallpaperGallery`){n(t===`gmail`?`gmail`:`wallpaper`),te();return}";
const DND_TOAST_GATE: &str = "function Kz(){let e=gj.getState();if(!e.summaryOn||md.getState().toast||_d.getState().radios.find(e=>e.kind===`dnd`)?.isOn)return;";
const DND_STORE_GATE: &str =
    "show:t=>{if(_d.getState().radios.find(e=>e.kind===`dnd`)?.isOn&&t.kind!==`error`)return;";
const MIC_PANEL: &str = "Mute or deafen the microphone. The state comes from Windows.";
const GMAIL_NO_SAMPLE: &str = "children:l?Dp(u):`-`";

#[test]
fn real_widget_controls_survive_a_frontend_rebuild() {
    let (path, js) = bundle();
    for (marker, label) in [
        (CONTROL_PANEL_FALLBACK, "action widget panels"),
        (CONTROL_ROUTE, "Gmail/wallpaper routing"),
        (DND_TOAST_GATE, "DND screen-time gate"),
        (DND_STORE_GATE, "DND toast-store gate"),
        (MIC_PANEL, "microphone status panel"),
    ] {
        assert_eq!(
            js.matches(marker).count(),
            1,
            "{}: missing {label}. Forced widgets fall back to an empty card.",
            path.display()
        );
    }
    assert_eq!(
        js.matches(GMAIL_NO_SAMPLE).count(),
        2,
        "{}: Gmail/Outlook are showing sample numbers while disconnected.",
        path.display()
    );
}

/// A panel-backed bar tile must be clickable even when it is not one of the
/// clock-style or `bf` action tiles. Without this wrapper, adding Todos,
/// Currency, Theme and other panels to the bar produces a dead tile.
const BAR_CLICK: &str = "onClick:()=>a(e),children:(0,U.jsx)(o,{})";

#[test]
fn bar_panel_clicks_survive_a_frontend_rebuild() {
    let (path, js) = bundle();
    assert_eq!(
        js.matches(BAR_CLICK).count(),
        1,
        "{}: the generic bar-tile click wrapper is gone. Re-apply it with \
         `python lumabar-clone/scripts/patch-frontend.py`.",
        path.display()
    );
}

/// 1.2.30 sizes fixed widgets from their live content (`oT`/`sT`) and the
/// bundled table (`tT`), instead of the old 400x460 fallback.
const WIDGET_SIZES: [&str; 2] = [
    "tT={search:{width:420,height:540}",
    "oT(e)??sT(e)??tT[e]",
];

#[test]
fn widget_popover_sizes_survive_a_frontend_rebuild() {
    let (path, js) = bundle();
    for pair in WIDGET_SIZES {
        assert_eq!(
            js.matches(pair).count(),
            1,
            "{}: missing native popover sizing `{pair}`. A rebuilt frontend falls \
             back to 400x460.",
            path.display()
        );
    }
}

/// The language tile refreshes at boot; without it the dock shows "–".
#[test]
fn language_boot_refresh_survives_a_frontend_rebuild() {
    let (path, js) = bundle();
    assert_eq!(
        js.matches("lw(cw.getState().refresh)").count(),
        1,
        "{}: the language boot refresh is gone; the dock tile falls back to \"-\"",
        path.display()
    );
}

#[test]
fn temperature_null_patch_is_not_applied_twice() {
    let (path, js) = bundle();
    assert_eq!(
        js.matches(NULL_GUARD).count(),
        1,
        "{}: the null guard appears more than once; the patch script is not idempotent",
        path.display()
    );
}

/// Minimized windows have no live DWM surface: registering a thumbnail for
/// one paints a solid teal rectangle over its preview card.
const MINIMIZED_PREVIEWS: &str = "windows.filter(w=>!w.isMinimized)";

/// The media popover keeps listening to `media://state` while it is open.
#[test]
fn media_popover_subscribes_while_open() {
    let (path, js) = bundle();
    assert_eq!(
        js.matches("pc(e=>{bc.setState").count(),
        1,
        "{}: the media popover no longer subscribes to media://state",
        path.display()
    );
}

#[test]
fn minimized_window_previews_are_excluded() {
    let (path, js) = bundle();
    assert_eq!(
        js.matches(MINIMIZED_PREVIEWS).count(),
        4,
         "{}: minimized-window filtering is missing from the preview payload, \
         width, click or show condition; a minimized window paints a solid \
         tile. Re-apply it with \
         `python lumabar-clone/scripts/patch-frontend.py`.",
        path.display()
    );
}


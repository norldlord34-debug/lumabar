//! Guards the edits made to the shipped frontend bundle.
//!
//! `dist/` is generated. Rebuilding the frontend produces a new bundle with no
//! patch, which silently reintroduces the `0 °C` reading on machines without a
//! thermal sensor. This test fails in that case, before an installer is built.
//!
//! 1.2.31 also changed minifier symbol names. The markers below are from the
//! exact 1.2.31 bundle (`index-9bF6b41l.js`), not from 1.2.30.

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

fn stylesheet() -> (PathBuf, String) {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri has a parent")
        .join("dist")
        .join("assets");
    let path = fs::read_dir(&assets)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", assets.display()))
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("index-") && name.ends_with(".css"))
        })
        .unwrap_or_else(|| panic!("no index-*.css under {}", assets.display()));
    let css = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
    (path, css)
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

/// The local widget and notification fixes still need to survive a bundle
/// replacement. They cover unhydrated stores, partial radio payloads, clock and
/// battery variants, Gmail/Outlook sample numbers and DND gating.
const PATCHED_MARKERS: [(&str, &str); 14] = [
    (
        "function FJ({entered:e,onClose:t}){let{items:r0,add:r,toggle:i,update:a,remove:o,clearDone:s}=Ql(),n=Array.isArray(r0)?r0:[],",
        "Todos unhydrated store",
    ),
    (
        "function MJ({entered:e,onClose:t}){let{items:r0,add:r,update:i,remove:a}=yu(),n=Array.isArray(r0)?r0:[],",
        "Notes unhydrated store",
    ),
    (
        "y=Ml(e=>e.task),b=null,x=new Map(),",
        "Todos focus task without reload",
    ),
    (
        "(0,B.useEffect)(()=>{e&&v.current?.focus()},[e]);",
        "Todos popover without store rehydrate",
    ),
    (
        "i=[...(Array.isArray(n)?n:[]),...(Array.isArray(r)?r:[])].map(e=>gd.has(e.kind)?",
        "Quick Toggles partial payload",
    ),
    (
        "c=Hd(Array.isArray(e)?e:[])",
        "Quick Toggles available list",
    ),
    (
        "battery:mh,batteryRing:mh,batteryCore:mh,batteryDots:mh,batteryGauge:mh,deviceBatteries:mh,sun:Sh",
        "battery style variants",
    ),
    (
        "clock:Jd,flipClock:Jd,segmentClock:Jd,clockWeather:Qf,media:",
        "clock style variants",
    ),
    (
        "if(t===`gmail`||t===`wallpaperGallery`){n(t===`gmail`?`gmail`:`wallpaper`),te();return}",
        "Gmail/wallpaper routing",
    ),
    (
        "function mB(){let e=kj.getState();if(!e.summaryOn||md.getState().toast||_d.getState().radios.find(e=>e.kind===`dnd`)?.isOn)return;",
        "DND screen-time gate",
    ),
    (
        "show:t=>{if(_d.getState().radios.find(e=>e.kind===`dnd`)?.isOn&&t.kind!==`error`)return;",
        "DND toast-store gate",
    ),
    (
        "children:l?Dp(u):`-`",
        "Gmail/Outlook no sample numbers",
    ),
    (
        "children:[l?`Unread`:`Not connected`,l&&d>0?",
        "Gmail/Outlook connect label",
    ),
    (
        "pT={search:{width:420,height:540}",
        "native popover sizes",
    ),
];

#[test]
fn local_ui_patches_survive_a_frontend_rebuild() {
    let (path, js) = bundle();
    for (marker, label) in PATCHED_MARKERS {
        let expected = if marker.starts_with("children:l?Dp(u)") {
            2
        } else if marker.starts_with("children:[l?`Unread`") {
            2
        } else {
            1
        };
        assert_eq!(
            js.matches(marker).count(),
            expected,
            "{}: missing {label} (`{marker}`). Re-apply it with \
             `python lumabar-clone/scripts/patch-frontend.py`.",
            path.display()
        );
    }
    assert_eq!(
        js.matches("??pT[e]??{width:400,height:460}").count(),
        1,
        "{}: widget size lookup changed; verify the native size table is still used",
        path.display()
    );
}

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

/// A 1.2.30 bundle must not be shipped as 1.2.31: the CSS build marker and the
/// new commands are direct evidence from the extracted 1.2.31 frontend.
#[test]
fn dist_is_the_1_2_31_frontend() {
    let (js_path, js) = bundle();
    let (css_path, css) = stylesheet();
    assert!(
        css.contains("--lb-mark:\"lbm-1.2.31-"),
        "{}: missing the 1.2.31 CSS build marker",
        css_path.display()
    );
    for marker in [
        "revenuePolarOverview",
        "feedback_upload_token",
        "file_drag",
        "set_dock_display_all",
    ] {
        assert!(
            js.contains(marker),
            "{}: missing 1.2.31 marker `{marker}`",
            js_path.display()
        );
    }
}

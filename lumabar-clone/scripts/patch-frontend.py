#!/usr/bin/env python3
"""Apply the small frontend edits that are still required after a rebuild.

1.2.31 changed the minified names, but the local fixes still have real call
sites. This script patches, fail-fast, exactly the markers present in
``index-9bF6b41l.js``:

1. Todos and Notes tolerate an unhydrated store and stop rehydrating it when
   their popover opens.
2. Quick Toggles tolerates a missing or partial radio payload and shows the
   available toggles.
3. Battery and clock style variants reuse their parent panel.
4. Gmail/Outlook do not show sample numbers while disconnected; forced action
   widgets route to their real panels.
5. DND gates screen-time summaries and toasts.
6. The temperature formatter returns an en dash when no sensor exists.
7. The glass layer covers the whole bar instead of each card.

The 1.2.30 ``LBWidgetPanels`` injection and the bar-tile click wrapper have no
call site in 1.2.31; they are intentionally not emitted. Four static additions
complete the UI:

- the one-time showcase bar preset;
- the Apps gallery card width cap;
- the dock's overflow-anchor opt-out;
- the dock overflow UI (edge fade, scroll buttons, persistent FIT), copied as
  ``dist/dock-ui.js`` and linked from ``index.html``.

Run after replacing ``dist/`` with the 1.2.31 assets:

    python lumabar-clone/scripts/patch-frontend.py

Exit codes: 0 patched or already patched, 1 a marker changed.
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# --- JavaScript edits -------------------------------------------------------

SJ_OLD = (
    "function FJ({entered:e,onClose:t}){let{items:n,add:r,toggle:i,update:a,remove:o,clearDone:s}=Ql(),"
)
SJ_NEW = (
    "function FJ({entered:e,onClose:t}){let{items:r0,add:r,toggle:i,update:a,remove:o,clearDone:s}=Ql(),"
    "n=Array.isArray(r0)?r0:[],"
)
IJ_OLD = "function MJ({entered:e,onClose:t}){let{items:n,add:r,update:i,remove:a}=yu(),"
IJ_NEW = (
    "function MJ({entered:e,onClose:t}){let{items:r0,add:r,update:i,remove:a}=yu(),"
    "n=Array.isArray(r0)?r0:[],"
)
FOCUS_OLD = "y=Ml(e=>e.task),b=NJ(0,2**53-1,e),x=new Map(b?.tasks.map(e=>[e.id,e.secs])),"
FOCUS_NEW = "y=Ml(e=>e.task),b=null,x=new Map(),"
EFFECT_OLD = "(0,B.useEffect)(()=>{e&&(v.current?.focus(),Ml.persist.rehydrate())},[e]);"
EFFECT_NEW = "(0,B.useEffect)(()=>{e&&v.current?.focus()},[e]);"
TOGGLES_OLD = "i=[...n,...r].map(e=>gd.has(e.kind)?"
TOGGLES_NEW = "i=[...(Array.isArray(n)?n:[]),...(Array.isArray(r)?r:[])].map(e=>gd.has(e.kind)?"
QUICK_OLD = "c=Kd(Hd(e),a,o,e)"
QUICK_NEW = "c=Hd(Array.isArray(e)?e:[])"
BATTERY_OLD = "battery:mh,sun:Sh"
BATTERY_NEW = (
    "battery:mh,batteryRing:mh,batteryCore:mh,batteryDots:mh,batteryGauge:mh,"
    "deviceBatteries:mh,sun:Sh"
)
CLOCK_OLD = "clock:Jd,media:"
CLOCK_NEW = "clock:Jd,flipClock:Jd,segmentClock:Jd,clockWeather:Qf,media:"

# 1.2.31 does not render the "Keep in recordings" row in Appearance. Keep the
# underlying store/command for the glass implementation, but remove the visible
# control and its command-palette entry from the shipped bundle.
RECORDINGS_ROW_OLD = (
    "d&&(0,W.jsx)(`div`,{className:`${TW} mt-4`,children:(0,W.jsxs)(`div`,{className:EW,"
    "children:[(0,W.jsxs)(`span`,{className:`flex flex-1 items-center gap-2 text-[15px] text-foreground`,"
    "children:[`Keep in recordings`,(0,W.jsx)(oH,{place:`settings/appearance/recordings`})]}),"
    "(0,W.jsx)(vU,{text:`For NVIDIA Instant Replay and game capture: the dock stays in recordings, "
    "and its glass stops following windows behind it.`}),(0,W.jsx)(zW,{on:l,onToggle:()=>u(!l),"
    "label:`Keep in recordings`})]})})"
)
RECORDINGS_ROW_NEW = "/* lumabar-no-recording-row */!1"
RECORDINGS_PALETTE_OLD = (
    "{id:`recordings`,label:`Keep in recordings`,section:`appearance`,"
    "words:`capture screen recording obs stream share`,near:`Theme`},"
)
RECORDINGS_CATALOG_OLD = (
    "{id:`keep_in_recordings`,label:`Keep in recordings`,kind:`switch`,"
    "hint:Ak(`the dock to stay visible in screen recordings`)}"
)

# The glass layer used to be clipped to the union of every widget card, so
# the refracting surface stopped at each card edge and the gaps showed the raw
# backdrop. The reference dock (glass.mp4) is one continuous slab: keep the
# row inset on the inner layer and let the outer layer cover the whole bar.
TEMPERATURE_OLD = (
    "return`${Math.round(t===`imperial`?e*9/5+32:e)}°"
    "${n?t===`imperial`?`F`:`C`:``}`}"
)
TEMPERATURE_NEW = (
    "if(e===null||e===void 0)return`–`;"
    "return`${Math.round(t===`imperial`?e*9/5+32:e)}°"
    "${n?t===`imperial`?`F`:`C`:``}`}"
)

GLASS_CLIP_OLD = 'c+u!==a&&(a=c+u,e.style.clipPath=c?`path("${c}")`:`inset(50%)`,t.style.clipPath=u)'
GLASS_CLIP_NEW = "c+u!==a&&(a=c+u,e.style.clipPath=`inset(0px)`,t.style.clipPath=u)"

WIDGET_PANEL_OLD = "if(g&&Ay[g])return(0,U.jsx)(Ay[g],{});let e=by.find(e=>e.id===g);"
WIDGET_PANEL_NEW = (
    "if(g&&Ay[g])return(0,U.jsx)(Ay[g],{});"
    "if(g&&LBWidgetPanels[g])return(0,U.jsx)(LBWidgetPanels[g],{});"
    "let e=by.find(e=>e.id===g);"
)
WIDGET_ROUTE_OLD = (
    "payload.startsWith(`widget:`)){let t=e.payload.slice(7);t===`todos`"
)
WIDGET_ROUTE_NEW = (
    "payload.startsWith(`widget:`)){let t=e.payload.slice(7);"
    "if(t===`gmail`||t===`wallpaperGallery`){n(t===`gmail`?`gmail`:`wallpaper`),te();return}"
    "t===`todos`"
)
DND_GATE_OLD = (
    "function mB(){let e=kj.getState();if(!e.summaryOn||md.getState().toast)return;"
)
DND_GATE_NEW = (
    "function mB(){let e=kj.getState();if(!e.summaryOn||md.getState().toast||"
    "_d.getState().radios.find(e=>e.kind===`dnd`)?.isOn)return;"
)
TOAST_DND_OLD = (
    "show:t=>{pd+=1;let n={...t,nonce:pd};"
    "e(e=>e.held?{queue:[...e.queue.filter(e=>!fd(e,n)),n]}:{toast:n})}"
)
TOAST_DND_NEW = (
    "show:t=>{if(_d.getState().radios.find(e=>e.kind===`dnd`)?.isOn&&t.kind!==`error`)return;"
    "pd+=1;let n={...t,nonce:pd};"
    "e(e=>e.held?{queue:[...e.queue.filter(e=>!fd(e,n)),n]}:{toast:n})}"
)
GMAIL_NUMBER_OLD = "children:Dp(u)"
GMAIL_NUMBER_NEW = "children:l?Dp(u):`-`"
GMAIL_LABEL_OLD = "children:[`Unread`,d>0?"
GMAIL_LABEL_NEW = "children:[l?`Unread`:`Not connected`,l&&d>0?"

CONTROL_PANELS_MARKER = "/* lumabar-real-widget-controls */"
CONTROL_PANELS = r'''/* lumabar-real-widget-controls */
function LbActionPanel(e){let{icon:t,title:n,detail:r,label:i,onClick:a}=e;return(0,U.jsxs)("div",{className:"flex h-full w-full flex-col items-center justify-center gap-3 p-6 text-center",children:[(0,U.jsx)(t,{className:"size-9 text-foreground"}),(0,U.jsx)("div",{className:"text-[15px] font-semibold text-foreground",children:n}),(0,U.jsx)("div",{className:"max-w-[280px] text-[12px] leading-relaxed text-foreground-muted",children:r}),(0,U.jsx)("button",{type:"button",onClick:a,className:"mt-1 rounded-full bg-[#0a84ff] px-4 py-2 text-[12px] font-semibold text-white active:scale-95",children:i})]})}
function LbDndPanel(){let{radios:e,toggle:t}=bd(),n=e.find(e=>e.kind==="dnd")?.isOn===!0;return(0,U.jsx)(LbActionPanel,{icon:wo,title:"Do Not Disturb",detail:n?"LumaBar notifications are silenced.":"LumaBar notifications are allowed. This does not change Windows Focus Assist.",label:n?"Turn off":"Turn on",onClick:()=>t("dnd",!n).catch(()=>{})})}
function LbCentered(e){return(0,U.jsx)("div",{className:"flex h-full w-full items-start justify-center p-3",children:e})}
function LbMicPanel(){return(0,U.jsxs)("div",{className:"flex h-full w-full flex-col items-center justify-center gap-3 p-6 text-center",children:[(0,U.jsx)("div",{className:"text-[15px] font-semibold text-foreground",children:"Microphone"}),(0,U.jsx)("div",{className:"max-w-[280px] text-[12px] leading-relaxed text-foreground-muted",children:"Mute or deafen the microphone. The state comes from Windows."}),(0,U.jsx)(LA,{})]})}
var LBWidgetPanels={notifications:()=>(0,U.jsx)(LbActionPanel,{icon:_o,title:"Notification Center",detail:"Open the Windows notification center and quick settings.",label:"Open",onClick:()=>Ad().catch(()=>{})}),keyboard:()=>(0,U.jsx)(LbActionPanel,{icon:Ko,title:"On-screen keyboard",detail:"Open the Windows touch keyboard.",label:"Open",onClick:()=>jd().catch(()=>{})}),dnd:LbDndPanel,brightness:()=>LbCentered((0,U.jsx)(EA,{})),micControl:LbMicPanel,topCpu:()=>LbCentered((0,U.jsx)(sO,{by:"cpu"})),topRam:()=>LbCentered((0,U.jsx)(sO,{by:"ram"}))};'''

# --- Static additions -------------------------------------------------------

SHOWCASE_MARKER = "lumabar-showcase-v3"
SHOWCASE_SCRIPT = """<script>
      // One-time showcase preset. The recovered bundle ships a solid bar and
      // an older profile can carry a legacy style/size; match the glass
      // showcase (iOS liquid glass, coloured widgets, dock at the bottom,
      // default size for this screen) once. Later Settings changes are kept.
      (function () {
        try {
          if (localStorage.getItem(\"lumabar-showcase-v3\") === \"1\") return;
          localStorage.setItem(
            \"ww-bar-style\",
            JSON.stringify({
              state: {
                style: \"iosGlass\",
                clearTiles: \"glass\",
                keepInRecordings: false,
                widgetStyle: \"color\",
              },
              version: 2,
            }),
          );
          localStorage.setItem(\"dock_edge\", \"bottom\");
          var sizeKey = \"ww-dock-size\";
          var raw = localStorage.getItem(sizeKey);
          var size = raw ? JSON.parse(raw) : { state: {}, version: 1 };
          size.state = size.state || {};
          size.state.size =
            window.screen && window.screen.height >= 1440 ? 1 : 0.75;
          size.version = 1;
          localStorage.setItem(sizeKey, JSON.stringify(size));
          localStorage.setItem(\"lumabar-showcase-v3\", \"1\");
        } catch (e) {}
      })();
    </script>"""

APPS_STYLE_MARKER = "lumabar-live-widget-fixes"
APPS_STYLE = """<style id="lumabar-live-widget-fixes">
.group.relative.flex-col.items-center:has([data-app-tile]){width:344px!important;max-width:344px!important;min-width:0!important}
.group.relative.flex-col.items-center:has([data-app-tile])>.relative{width:344px!important;max-width:344px!important;min-width:0!important;overflow:hidden!important;border-radius:18px}
</style>"""

DOCK_OVERFLOW_RULE = '[data-dock-surface="bar"]>div{overflow-anchor:none}'

# The stock bar hides its horizontal scrollbar. This same-origin script adds
# the edge fade, scroll buttons and the persistent FIT mode. It is copied into
# dist on every patch so a rebuild cannot silently lose the UI fix.
DOCK_UI_SOURCE = ROOT / "scripts" / "dock-ui.js"
DOCK_UI_TARGET = ROOT / "dist" / "dock-ui.js"
DOCK_UI_TAG = '<script defer src="/dock-ui.js"></script>'
DOCK_UI_MARKER = 'src="/dock-ui.js"'


def entry() -> Path:
    """Return the hashed JS entry referenced by ``dist/index.html``."""
    dist = ROOT / "dist"
    html = (dist / "index.html").read_text(encoding="utf-8")
    if "assets/" not in html:
        raise SystemExit("dist/index.html has no assets/ reference")
    rest = html[html.index("assets/") :]
    return dist / rest[: rest.index('"')]


def replace_once(js: str, old: str, new: str, label: str, path: Path) -> str:
    """Replace one exact minified marker, or verify it is already replaced."""
    if new in js:
        print(f"{label}: already patched")
        return js
    count = js.count(old)
    if count != 1:
        raise SystemExit(f"{path}: {label}: expected one marker, found {count}")
    print(f"{label}: patched")
    return js.replace(old, new, 1)


def patch_todos_popover(js: str, path: Path) -> str:
    """Make Todos/Notes survive an unhydrated store and drop the reload hook."""
    for old, new, label in (
        (SJ_OLD, SJ_NEW, "todos items"),
        (IJ_OLD, IJ_NEW, "notes items"),
        (FOCUS_OLD, FOCUS_NEW, "todos focus reload"),
        (EFFECT_OLD, EFFECT_NEW, "todos mount reload"),
    ):
        js = replace_once(js, old, new, label, path)
    return js


def patch_toggles(js: str, path: Path) -> str:
    """Handle a missing/partial radio payload and show the available toggles."""
    js = replace_once(js, TOGGLES_OLD, TOGGLES_NEW, "toggles arrays", path)
    return replace_once(js, QUICK_OLD, QUICK_NEW, "toggles available", path)


def patch_widget_aliases(js: str, path: Path) -> str:
    """Give the battery and clock style variants a useful panel."""
    for old, new, label in (
        (BATTERY_OLD, BATTERY_NEW, "battery variants"),
        (CLOCK_OLD, CLOCK_NEW, "clock variants"),
    ):
        js = replace_once(js, old, new, label, path)
    return js


def patch_temperature(js: str, path: Path) -> str:
    """Do not render 0 °C when a machine exposes no thermal sensor."""
    return replace_once(js, TEMPERATURE_OLD, TEMPERATURE_NEW, "temperature null guard", path)


def patch_recordings_row(js: str, path: Path) -> str:
    """Remove the Appearance row that the official 1.2.31 does not render."""
    if RECORDINGS_ROW_OLD in js:
        js = js.replace(RECORDINGS_ROW_OLD, RECORDINGS_ROW_NEW, 1)
        print("recordings row: patched")
    elif RECORDINGS_ROW_NEW in js:
        print("recordings row: already patched")
    else:
        raise SystemExit(f"{path}: recordings row: marker not found")

    if RECORDINGS_PALETTE_OLD in js:
        js = js.replace(RECORDINGS_PALETTE_OLD, "", 1)
        print("recordings palette: patched")
    else:
        print("recordings palette: already patched")

    if RECORDINGS_CATALOG_OLD in js:
        js = js.replace(RECORDINGS_CATALOG_OLD, "", 1)
        print("recordings catalog: patched")
    else:
        print("recordings catalog: already patched")
    return js


def patch_continuous_glass(js: str, path: Path) -> str:
    """Let the liquid-glass shader cover the whole bar, not just each card."""
    return replace_once(js, GLASS_CLIP_OLD, GLASS_CLIP_NEW, "continuous glass", path)


def replace_count(js: str, old: str, new: str, count: int, label: str, path: Path) -> str:
    """Replace an exact marker that deliberately appears more than once."""
    if js.count(new) == count and js.count(old) == 0:
        print(f"{label}: already patched")
        return js
    found = js.count(old)
    if found != count:
        raise SystemExit(f"{path}: {label}: expected {count} markers, found {found}")
    print(f"{label}: patched")
    return js.replace(old, new)


def patch_widget_controls(js: str, path: Path) -> str:
    """Give every action widget a real panel and remove sample Gmail numbers."""
    for old, new, label in (
        (WIDGET_ROUTE_OLD, WIDGET_ROUTE_NEW, "gmail/wallpaper routing"),
        (DND_GATE_OLD, DND_GATE_NEW, "DND screen-time gate"),
        (TOAST_DND_OLD, TOAST_DND_NEW, "DND toast gate"),
    ):
        js = replace_once(js, old, new, label, path)

    js = replace_count(
        js, GMAIL_NUMBER_OLD, GMAIL_NUMBER_NEW, 2, "gmail/outlook sample numbers", path
    )
    js = replace_count(
        js, GMAIL_LABEL_OLD, GMAIL_LABEL_NEW, 2, "gmail/outlook connect label", path
    )

    # 1.2.31 no longer renders forced action widgets through the old `Ay`
    # table, so the 1.2.30 `LBWidgetPanels` injection has no call site. It is
    # intentionally gone: keeping it would ship dead code and a patch that
    # cannot be validated against the bundle.
    return js


JS_PATCHES = (
    patch_todos_popover,
    patch_toggles,
    patch_widget_aliases,
    patch_widget_controls,
    patch_temperature,
    patch_recordings_row,
    patch_continuous_glass,
)


def patch_js(js: str, path: Path) -> str:
    for patch in JS_PATCHES:
        js = patch(js, path)
    return js


def patch_static() -> int:
    """Apply the three HTML/CSS additions, each guarded by its own marker."""
    index = ROOT / "dist" / "index.html"
    html = index.read_text(encoding="utf-8")

    if SHOWCASE_MARKER not in html:
        anchor = '<script type="module"'
        if html.count(anchor) != 1:
            raise SystemExit(
                f"{index}: expected one module script tag, found {html.count(anchor)}"
            )
        html = html.replace(anchor, SHOWCASE_SCRIPT + "\n    " + anchor, 1)
        index.write_text(html, encoding="utf-8", newline="\n")
        print("showcase preset: patched")
    else:
        print("showcase preset: already patched")

    html = index.read_text(encoding="utf-8")
    if APPS_STYLE_MARKER not in html:
        if html.count("</head>") != 1:
            raise SystemExit(f"{index}: expected one </head>")
        html = html.replace("</head>", APPS_STYLE + "\n</head>", 1)
        index.write_text(html, encoding="utf-8", newline="\n")
        print("apps gallery card: patched")
    else:
        print("apps gallery card: already patched")

    assets = ROOT / "dist" / "assets"
    candidates = sorted(assets.glob("index-*.css"))
    if not candidates:
        raise SystemExit(f"{assets}: no index-*.css found")
    css = candidates[0]
    text = css.read_text(encoding="utf-8")
    if DOCK_OVERFLOW_RULE not in text:
        css.write_text(
            text.rstrip("\n") + "\n" + DOCK_OVERFLOW_RULE + "\n",
            encoding="utf-8",
            newline="\n",
        )
        print(f"dock overflow anchor: patched in {css.name}")
    else:
        print("dock overflow anchor: already patched")

    if not DOCK_UI_SOURCE.exists():
        raise SystemExit(f"{DOCK_UI_SOURCE}: dock overflow UI source is missing")
    source = DOCK_UI_SOURCE.read_text(encoding="utf-8")
    if not DOCK_UI_TARGET.exists() or DOCK_UI_TARGET.read_text(encoding="utf-8") != source:
        DOCK_UI_TARGET.write_text(source, encoding="utf-8", newline="\n")
        print("dock overflow UI: copied")
    else:
        print("dock overflow UI: already copied")

    html = index.read_text(encoding="utf-8")
    if DOCK_UI_MARKER not in html:
        if html.count("</head>") != 1:
            raise SystemExit(f"{index}: expected one </head>")
        html = html.replace("</head>", DOCK_UI_TAG + "\n</head>", 1)
        index.write_text(html, encoding="utf-8", newline="\n")
        print("dock overflow UI: linked")
    else:
        print("dock overflow UI: already linked")
    return 0


def main() -> int:
    patch_static()
    path = entry()
    js = path.read_text(encoding="utf-8")
    patched = patch_js(js, path)
    if patched == js:
        print(f"already patched: {path}")
        return 0
    path.write_text(patched, encoding="utf-8", newline="\n")
    print(f"patched: {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

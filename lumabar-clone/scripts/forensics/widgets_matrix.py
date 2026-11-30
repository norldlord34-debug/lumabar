#!/usr/bin/env python3
"""F5 - 110 widgets 1x1, measured against the running LumaBar 1.2.30 clone.

For every id in .widget_ids.json the probe records:

  * the gallery card (reposo and hover screenshots) and its category,
  * the live popover: size, visible text, blank/empty/data classification,
  * the Tauri commands invoked while it mounts (IPC hook, real args),
  * a SHA-256 for every PNG.

Usage:
    python scripts/forensics/widgets_matrix.py --inspect
    python scripts/forensics/widgets_matrix.py --run
    python scripts/forensics/widgets_matrix.py --verify
"""
from __future__ import annotations

import argparse
import base64
import csv
import hashlib
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from settings_matrix import CDP, ipc_events, main_window, popover, install_hook  # noqa: E402

ROOT = Path(r"E:/PROYECTS/lumabar")
CLONE = ROOT / "lumabar-clone"
EVIDENCE = ROOT / "evidencia-ui" / "f5"
CSV_PATH = CLONE / "docs" / "forense" / "widgets-1.2.30.csv"
IDS = json.loads((CLONE / ".widget_ids.json").read_text(encoding="utf-8"))
SIZES = json.loads((ROOT / "evidencia-ui" / "widget-sizes.json").read_text(encoding="utf-8"))
STATES = ["galeria", "galeria-hover", "popover"]

GALLERY = """[...document.querySelectorAll('[role=dialog]')].find(x=>!x.closest('[style*="-20000px"]') && x.getAttribute('aria-label')==='Widgets')"""


def shot(c, path: Path, clip: dict):
    # Clipped captures drop CSS :hover; take the viewport and crop locally.
    import io
    from PIL import Image
    if not getattr(c, "dpr", None):
        c.dpr = c.eval("devicePixelRatio") or 1
    r = c.send("Page.captureScreenshot", format="png")
    img = Image.open(io.BytesIO(base64.b64decode(r["data"])))
    box = (round(clip["x"] * c.dpr), round(clip["y"] * c.dpr),
           round((clip["x"] + clip["width"]) * c.dpr),
           round((clip["y"] + clip["height"]) * c.dpr))
    path.parent.mkdir(parents=True, exist_ok=True)
    img.crop(box).save(path)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def open_gallery(main, c):
    # kind=centre is the widget gallery itself (110 tiles); kind=menu is the
    # four-entry popover. No click is needed to reach the gallery.
    main.eval("window.__TAURI_INTERNALS__.invoke('popover_show', {kind:'center', left: 240, "
              "barBase: 76, barAtTop: false, width: 1080, height: 620, gap: 8, margin: 14, focus: false})")
    time.sleep(1.2)
    if not c.eval(f"!!({GALLERY})"):
        raise RuntimeError("gallery dialog did not open")


def card_defs(c):
    """Return [{id, category, name, idx}] from the gallery, in DOM order."""
    js = """(() => {
      const d = %s; if(!d) return null;
      const out = [];
      d.querySelectorAll('section[data-group]').forEach(sec => {
        sec.querySelectorAll('[data-picker-tile]').forEach((el, i) => {
          const attrs = {};
          for (const a of el.attributes) if (a.name.startsWith('data-')) attrs[a.name] = a.value;
          const card = el.closest('.group') || el.parentElement;
          const preview = card && card.querySelector('section[aria-label]');
          out.push({attrs, group: sec.dataset.group, text: (el.innerText||'').replace(/\\s+/g,' ').trim().slice(0,120),
                    name: preview ? preview.getAttribute('aria-label') : null,
                    aria: el.getAttribute('aria-label')});
        });
      });
      return out;
    })()""" % GALLERY
    raw = c.eval(js) or []
    defs = []
    for i, item in enumerate(raw):
        attrs = item["attrs"]
        # Cards carry no id: they are ordered exactly like the 110-id inventory
        # harvested from the same grid. The tile's overlay names the widget.
        wid = IDS[i] if i < len(IDS) else None
        defs.append({"id": wid, "category": item["group"], "text": item["text"],
                     "name": item.get("name"), "aria": item.get("aria"),
                     "idx": i, "attrs": attrs})
    return defs


def gallery_card_rect(c, idx):
    return c.eval("""(() => { const d=%s; const els=[...d.querySelectorAll('section[data-group] [data-picker-tile]')];
      const el=els[%d]; if(!el) return null; el.scrollIntoView({block:'center',inline:'nearest'});
      const r=el.getBoundingClientRect(); if(!r.width) return null;
      return {x:r.x,y:r.y,w:r.width,h:r.height}; })()""" % (GALLERY, idx))


def gallery_shots(c, defs, out_dir: Path):
    keep = {}
    for i, d in enumerate(defs):
        if not d["id"]:
            continue
        rr = gallery_card_rect(c, d["idx"])
        if not rr:
            continue
        clip = {"x": max(0, rr["x"] - 6), "y": max(0, rr["y"] - 6),
                "width": rr["w"] + 12, "height": rr["h"] + 12}
        c.mouse("mouseMoved", 5, 5)
        time.sleep(0.25)
        p1 = out_dir / f"{i+1:03d}-{d['id']}-galeria.png"
        h1 = shot(c, p1, clip)
        c.mouse("mouseMoved", rr["x"] + rr["w"] / 2, rr["y"] + rr["h"] / 2)
        time.sleep(0.35)
        p2 = out_dir / f"{i+1:03d}-{d['id']}-galeria-hover.png"
        h2 = shot(c, p2, clip)
        keep[d["id"]] = {"galeria": p1, "galeria-hover": p2,
                         "h": {"galeria": h1, "galeria-hover": h2}}
    return keep


def show_widget(main, c, wid):
    c.eval("window.__probe_calls=[]")
    c.drain()
    w, h = SIZES.get(wid, [420, 520])
    main.eval("window.__TAURI_INTERNALS__.invoke('popover_show', {kind:'widget:%s', left: 240, "
              "barBase: 76, barAtTop: false, width: %d, height: %d, gap: 8, margin: 14, focus: false})"
              % (wid, w, h))
    time.sleep(1.4)
    hook = c.eval("window.__probe_calls || []")
    wire = ipc_events(c.drain())
    return hook + wire


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--inspect", action="store_true")
    ap.add_argument("--run", action="store_true")
    ap.add_argument("--verify", action="store_true")
    args = ap.parse_args()
    if args.verify:
        problems = []
        with CSV_PATH.open(encoding="utf-8", newline="") as f:
            rows = list(csv.DictReader(f))
        for row in rows:
            for state in STATES:
                p = Path(row[f"{state}_file"])
                if not p.exists():
                    problems.append(f"{row['id']} {state}: missing")
                elif hashlib.sha256(p.read_bytes()).hexdigest() != row[f"{state}_sha256"]:
                    problems.append(f"{row['id']} {state}: sha mismatch")
        print(f"widgets={len(rows)} shots={len(rows)*3}")
        print("OK" if not problems else "\n".join(problems[:20]))
        sys.exit(0 if not problems else 1)
    if not (args.inspect or args.run):
        ap.error("pass --inspect or --run")

    m = main_window()
    c = popover()
    install_hook(c)
    open_gallery(m, c)
    defs = card_defs(c)
    print(f"cards={len(defs)} mapped={sum(1 for d in defs if d['id'])}")
    if args.inspect:
        print(json.dumps([d for d in defs if not d["id"]][:12], ensure_ascii=False, indent=1)[:4000])
        print(json.dumps(defs[:3], ensure_ascii=False, indent=1)[:2000])
        m.close(); c.close(); return

    EVIDENCE.mkdir(parents=True, exist_ok=True)
    gdir = EVIDENCE / "gallery"
    pdir = EVIDENCE / "popover"
    gdir.mkdir(exist_ok=True); pdir.mkdir(exist_ok=True)
    shots = gallery_shots(c, defs, gdir)

    rows = []
    for d in defs:
        wid = d["id"]
        if not wid:
            continue
        calls = show_widget(m, c, wid)
        w, h = c.eval("[innerWidth, innerHeight]")
        text = (c.eval("(document.body.innerText || '').replace(/\\s+/g,' ').trim()") or "")
        has_fixed = c.eval("!!document.querySelector('[data-fixed-widget]')")
        skeleton = c.eval("!!document.querySelector('.animate-pulse')")
        # The shell pads the window by 14 px on each side; the widget content
        # is exactly the requested width x height.
        clip = {"x": 14, "y": 14, "width": max(1, w - 28), "height": max(1, h - 28)}
        pp = pdir / f"{len(rows)+1:03d}-{wid}.png"
        ph = shot(c, pp, clip)
        empty = bool(re.search(r"(?i)\\b(connect|not connected|no data|nothing|set up|sign in|add .* to see|unavailable)\\b", text)) and len(text) < 400
        if not text and not has_fixed:
            state = "blank"
        elif skeleton:
            state = "skeleton"
        elif empty:
            state = "empty"
        else:
            state = "data"
        uniq = []
        seen = set()
        for call in calls:
            if call["cmd"] in ("selfcheck_report",):
                continue
            key = (call["cmd"], json.dumps(call["args"], sort_keys=True))
            if key in seen:
                continue
            seen.add(key)
            uniq.append(call)
        g = shots.get(wid, {})
        rows.append({
            "id": wid,
            "category": d["category"],
            "name": d.get("name") or d.get("aria") or d["text"],
            "w": w, "h": h,
            "state": state,
            "text": text[:500],
            "text_len": len(text),
            "commands": ", ".join(sorted({x["cmd"] for x in uniq})),
            "payload": json.dumps(uniq, ensure_ascii=False)[:600],
            "galeria_file": str(g.get("galeria", "")),
            "galeria_sha256": g.get("h", {}).get("galeria", ""),
            "galeria-hover_file": str(g.get("galeria-hover", "")),
            "galeria-hover_sha256": g.get("h", {}).get("galeria-hover", ""),
            "popover_file": str(pp),
            "popover_sha256": ph,
            "notes": "",
        })
        print(f"{len(rows):03d}/{len(defs)} {wid:22} {state:8} {w}x{h} {rows[-1]['commands'][:50]}", flush=True)

    cols = ["id", "category", "name", "w", "h", "state", "text", "text_len",
            "commands", "payload", "galeria_file", "galeria_sha256",
            "galeria-hover_file", "galeria-hover_sha256", "popover_file", "popover_sha256", "notes"]
    with CSV_PATH.open("w", encoding="utf-8", newline="") as f:
        wtr = csv.DictWriter(f, fieldnames=cols)
        wtr.writeheader()
        for r in rows:
            wtr.writerow(r)
    manifest = {"source": "live widget gallery + popover, LumaBar clone 1.2.30, WebView2 CDP",
                "widgets": len(rows), "expected": len(IDS),
                "states": STATES, "csv": str(CSV_PATH), "shots": str(EVIDENCE)}
    (EVIDENCE / "manifest.json").write_text(json.dumps(manifest, indent=1), encoding="utf-8")
    print(json.dumps(manifest, indent=1))
    m.close(); c.close()


if __name__ == "__main__":
    main()

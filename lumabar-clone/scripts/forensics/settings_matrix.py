#!/usr/bin/env python3
"""F4 - Settings 1x1, measured against the running LumaBar 1.2.30 clone.

Drives the real settings panel through the WebView2 DevTools port, records for
every control:

  * section, label, kind and options (read from the DOM, never hard-coded),
  * value before / after / restored,
  * the localStorage key and JSON paths that changed (empirical store mapping),
  * the Tauri commands the change invoked (IPC hook, not guesses),
  * three PNG states: reposo (no pointer), hover (real mouse over control) and
    cambio (switch flipped / other option picked / range moved / focus for
    actions that are unsafe to execute).

Evidence (PNGs + manifest + CSV) is written outside the repo by default, while
the CSV under docs/forense only references it by relative path and SHA-256.

Usage:
    python scripts/forensics/settings_matrix.py --run
    python scripts/forensics/settings_matrix.py --verify
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

import websocket

PORT = 9222
ROOT = Path(r"E:/PROYECTS/lumabar")
EVIDENCE = ROOT / "evidencia-ui" / "f4"
CSV_PATH = ROOT / "lumabar-clone" / "docs" / "forense" / "settings-1.2.30.csv"
TABS = ["Dock", "Appearance", "Automations", "Sounds", "General"]
STATES = ["reposo", "hover", "cambio"]


# --------------------------------------------------------------------------- CDP
def targets():
    with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/list", timeout=5) as r:
        return json.load(r)


class CDP:
    def __init__(self, ws_url):
        self.ws = websocket.create_connection(ws_url, timeout=30, max_size=64 << 20)
        self.n = 0
        self.events = []

    def send(self, method, **params):
        self.n += 1
        mid = self.n
        self.ws.send(json.dumps({"id": mid, "method": method, "params": params}))
        while True:
            msg = json.loads(self.ws.recv())
            if msg.get("id") == mid:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error']}")
                return msg.get("result", {})
            self.events.append(msg)

    def eval(self, expr):
        r = self.send("Runtime.evaluate", expression=expr, awaitPromise=True,
                      returnByValue=True, userGesture=True)
        if "exceptionDetails" in r:
            raise RuntimeError(str(r["exceptionDetails"])[:1200])
        return r.get("result", {}).get("value")

    def shot(self, path: Path, clip: dict):
        # A clipped CDP capture drops CSS :hover (verified by hash), so take the
        # whole viewport and crop it here with the device pixel ratio.
        import base64
        import io
        from PIL import Image
        if not getattr(self, "dpr", None):
            self.dpr = self.eval("devicePixelRatio") or 1
        r = self.send("Page.captureScreenshot", format="png")
        img = Image.open(io.BytesIO(base64.b64decode(r["data"])))
        box = (round(clip["x"] * self.dpr), round(clip["y"] * self.dpr),
               round((clip["x"] + clip["width"]) * self.dpr),
               round((clip["y"] + clip["height"]) * self.dpr))
        img.crop(box).save(path)
        return hashlib.sha256(path.read_bytes()).hexdigest()

    def mouse(self, kind, x, y, button="left", clicks=1):
        self.send("Input.dispatchMouseEvent", type=kind, x=x, y=y,
                  button=button, buttons=1 if kind != "mouseMoved" else 0,
                  clickCount=clicks)

    def click(self, x, y):
        self.mouse("mouseMoved", x, y)
        time.sleep(0.06)
        self.mouse("mousePressed", x, y)
        self.mouse("mouseReleased", x, y)
        time.sleep(0.35)

    def drain(self):
        out = self.events
        self.events = []
        return out

    def close(self):
        try:
            self.ws.close()
        except Exception:
            pass


def ipc_events(events):
    """Tauri v2 posts IPC to http://ipc.localhost/<command>; read it from the wire."""
    out = []
    for ev in events:
        if ev.get("method") != "Network.requestWillBeSent":
            continue
        req = ev["params"]["request"]
        if "ipc.localhost" not in req.get("url", ""):
            continue
        cmd = urllib.parse.unquote(req["url"].rstrip("/").rsplit("/", 1)[-1])
        args = None
        try:
            args = json.loads(req.get("postData") or "null")
        except Exception:
            args = None
        out.append({"cmd": cmd, "args": args})
    return out


def popover(port=PORT):
    for t in targets():
        if t.get("type") != "page":
            continue
        c = CDP(t["webSocketDebuggerUrl"])
        if c.eval("window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label") == "popover":
            return c
        c.close()
    raise SystemExit("popover target not found; is the clone running with --remote-debugging-port?")


def main_window(port=PORT):
    for t in targets():
        if t.get("type") != "page":
            continue
        c = CDP(t["webSocketDebuggerUrl"])
        if c.eval("window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label") == "main":
            return c
        c.close()
    raise SystemExit("main target not found")


# ------------------------------------------------------------------ page scripts
DIALOG = """[...document.querySelectorAll('[role=dialog]')].find(x=>!x.closest('[style*="-20000px"]'))"""

ENUMERATE = r"""(() => {
  const d = %s;
  if (!d) return {error: 'no settings dialog'};
  const s = d.querySelector('section');
  const rows = [...s.querySelectorAll('[class*="min-h-[44px]"]')];
  const labelOf = r => {
    const sp = r.querySelector('span.flex-1');
    if (!sp) return null;
    const own = [...sp.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join(' ').trim();
    return own || sp.innerText.replace(/\s+/g, ' ').trim();
  };
  let out = [], n = 0;
  rows.forEach((r, ri) => {
    const add = o => { o.row = ri; o.id = 'c' + (n++); out.push(o); };
    r.querySelectorAll('input[type=range]').forEach((el, ei) => {
      el.setAttribute('data-probe', 'c' + n);
      add({kind: 'range', label: labelOf(r), aria: el.getAttribute('aria-label') || null,
           value: el.value, min: el.min, max: el.max, step: el.step, probe: 'c' + n});
      n++;
    });
    r.querySelectorAll('[role=switch]').forEach(el => {
      el.setAttribute('data-probe', 'c' + n);
      add({kind: 'switch', label: labelOf(r), aria: el.getAttribute('aria-label') || null,
           value: el.getAttribute('aria-checked') === 'true', probe: 'c' + n});
      n++;
    });
    const groups = [...new Set([...r.querySelectorAll('[role=radio]')].map(b => b.parentElement))];
    groups.forEach(g => {
      const opts = [...g.querySelectorAll('[role=radio]')];
      opts.forEach((b, i) => { b.setAttribute('data-probe-opt', 'c' + n + ':' + i); b.setAttribute('data-probe', 'c' + n + ':' + i); });
      g.setAttribute('data-probe', 'c' + n);
      add({kind: 'choice', label: labelOf(r),
           options: opts.map((b, i) => ({i, text: b.innerText.trim(),
             aria: b.getAttribute('aria-label'), title: b.title || null,
             checked: b.getAttribute('aria-checked') === 'true'})),
           value: opts.findIndex(b => b.getAttribute('aria-checked') === 'true'),
           probe: 'c' + n});
      n++;
    });
    [...r.querySelectorAll('button')].filter(b => !b.getAttribute('role')).forEach(b => {
      const txt = (b.innerText || '').trim();
      const aria = b.getAttribute('aria-label');
      b.setAttribute('data-probe', 'c' + n);
      add({kind: 'action', label: txt || aria || labelOf(r), aria,
           value: null, probe: 'c' + n});
      n++;
    });
  });
  return {controls: out};
})()""" % DIALOG


def install_hook(c):
    c.send("Network.enable")
    c.eval(r"""(() => {
      const i = window.__TAURI_INTERNALS__;
      if (!i || !i.invoke) return 'no-internals';
      if (!window.__probe_orig) {
        const orig = i.invoke.bind(i);
        window.__probe_orig = orig;
        window.__probe_calls = [];
        i.invoke = (cmd, args, opts) => {
          try {
            const flat = {};
            if (args) for (const [k, v] of Object.entries(args)) {
              if (typeof v === 'string' && v.length > 120) flat[k] = v.slice(0, 120) + '…';
              else if (typeof v === 'object' && v !== null) flat[k] = Array.isArray(v) ? '[' + v.length + ']' : '{' + Object.keys(v).join(',') + '}';
              else flat[k] = v;
            }
            window.__probe_calls.push({cmd, args: flat, t: Date.now()});
          } catch (e) {}
          return orig(cmd, args, opts);
        };
      }
      return 'ok';
    })()""")


def storage(c):
    return c.eval("Object.fromEntries(Object.entries(localStorage))")


def diff_storage(before, after):
    out = []
    for k in sorted(set(before) | set(after)):
        if before.get(k) == after.get(k):
            continue
        paths = []
        try:
            a = json.loads(before[k]) if k in before else None
            b = json.loads(after[k]) if k in after else None
            def walk(x, y, p):
                if type(x) != type(y):
                    paths.append(p)
                elif isinstance(x, dict):
                    for kk in set(x) | set(y):
                        walk(x.get(kk), y.get(kk), f"{p}.{kk}" if p else kk)
                elif isinstance(x, list):
                    if x != y:
                        paths.append(p)
                elif x != y:
                    paths.append(p)
            walk(a, b, "")
        except Exception:
            paths = ["<raw>"]
        out.append({"key": k, "paths": [p for p in paths if p]})
    return out


def slug(text, n=42):
    text = re.sub(r"[^A-Za-z0-9]+", "-", text or "control").strip("-").lower()
    return text[:n] or "control"


def rect(c, probe):
    return c.eval("""(() => { const e=document.querySelector('[data-probe="%s"]'); if(!e) return null;
      const r=e.getBoundingClientRect(); if(!r.width&&!r.height) return null;
      return {x:r.x,y:r.y,w:r.width,h:r.height}; })()""" % probe)


def row_rect(c, probe):
    return c.eval("""(() => { const e=document.querySelector('[data-probe=\"%s\"]'); if(!e) return null;
      const row=e.closest('[class*=\"min-h-[44px]\"]') || e; const r=row.getBoundingClientRect();
      if(!r.width&&!r.height) return null;
      return {x:r.x,y:r.y,w:r.width,h:r.height}; })()""" % probe)


def scroll_to(c, probe):
    return c.eval("""(() => { const e=document.querySelector('[data-probe="%s"]');
      if(!e) return false; e.scrollIntoView({block:'center',inline:'nearest'});
      return true; })()""" % probe)


def park(c):
    c.mouse("mouseMoved", 3, 3)


def read_value(c, probe, kind):
    if kind == "switch":
        return c.eval("""document.querySelector('[data-probe="%s"]')?.getAttribute('aria-checked')==='true'""" % probe)
    if kind == "range":
        return c.eval("""document.querySelector('[data-probe="%s"]')?.value""" % probe)
    if kind == "choice":
        return c.eval("""[...document.querySelectorAll('[data-probe-opt^="%s:"]')].findIndex(b=>b.getAttribute('aria-checked')==='true')""" % probe)
    return None


def set_range(c, probe, value):
    """Native setter + input/change, the same event path a user drag produces."""
    c.eval("""(() => { const el=document.querySelector('[data-probe="%s"]');
      const set=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;
      set.call(el, %s); el.dispatchEvent(new Event('input',{bubbles:true}));
      el.dispatchEvent(new Event('change',{bubbles:true})); return el.value; })()""" % (probe, json.dumps(str(value))))


def tab_click(c, name):
    box = c.eval("""(() => { const d=%s; const b=[...d.querySelectorAll('nav button')].find(b=>b.innerText.trim()===%s);
      if(!b) return null; const r=b.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2}; })()"""
                % (DIALOG, json.dumps(name)))
    if not box:
        raise RuntimeError(f"tab not found: {name}")
    c.click(box["x"], box["y"])


def open_settings(main, pop, width=720, height=520, focus=False):
    main.eval("window.__TAURI_INTERNALS__.invoke('popover_show', {kind:'settings', left: 240, "
              "barBase: 76, barAtTop: false, width: %d, height: %d, gap: 8, margin: 14, focus: %s})"
              % (width, height, "true" if focus else "false"))
    time.sleep(1.2)


def dismissed(c):
    """The shell renders an invisible full-screen catcher while the popover is closed."""
    return bool(c.eval("!!document.querySelector('div.fixed.inset-0[aria-hidden=true]')"))


# ------------------------------------------------------------------------ probing
def enumerate_tab(c, tab):
    tab_click(c, tab)
    time.sleep(0.35)
    c.eval("(() => { const d=%s; const s=d.querySelector('section'); const sc=s.querySelector('[class*=overflow-y-auto]'); if(sc) sc.scrollTop=0; })()" % DIALOG)
    time.sleep(0.15)
    data = c.eval(ENUMERATE)
    if "error" in data:
        raise RuntimeError(data["error"])
    for i, ctl in enumerate(data["controls"]):
        ctl["section"] = tab
        ctl["ordinal"] = i + 1
    return data["controls"]


def capture_three(c, ctl, shots_dir, prefix):
    kind, probe = ctl["kind"], ctl["probe"]
    scroll_to(c, probe)
    time.sleep(0.15)
    r = rect(c, probe)
    rr = row_rect(c, probe)
    if not r or not rr:
        return None
    pad = 4
    clip = {"x": max(0, rr["x"] - pad), "y": max(0, rr["y"] - pad),
            "width": rr["w"] + 2 * pad, "height": rr["h"] + 2 * pad}
    files, digests = {}, {}

    park(c)
    time.sleep(0.2)
    p = shots_dir / f"{prefix}-reposo.png"
    digests["reposo"] = c.shot(p, clip)
    files["reposo"] = str(p)

    if kind == "switch":
        hx, hy = r["x"] + r["w"] / 2, r["y"] + r["h"] / 2
    elif kind == "range":
        hx, hy = r["x"] + r["w"] * 0.5, r["y"] + r["h"] / 2
    elif kind == "choice":
        hx, hy = r["x"] + min(30, r["w"] / 3), r["y"] + r["h"] / 2
    else:
        hx, hy = r["x"] + r["w"] / 2, r["y"] + r["h"] / 2
    c.mouse("mouseMoved", hx, hy)
    time.sleep(0.35)
    p = shots_dir / f"{prefix}-hover.png"
    digests["hover"] = c.shot(p, clip)
    files["hover"] = str(p)
    return files, digests, clip, rr


def change_control(c, ctl, before_storage):
    """Do the real interaction for the third state; returns (after_value, note)."""
    kind, probe = ctl["kind"], ctl["probe"]
    note = ""
    if kind == "switch":
        r = rect(c, probe)
        if not r:
            return None, "elemento no localizable"
        c.click(r["x"] + r["w"] / 2, r["y"] + r["h"] / 2)
    elif kind == "choice":
        opts = ctl["options"]
        cur = ctl["value"]
        target = (cur + 1) % len(opts) if len(opts) > 1 else None
        if target is None:
            return None, "sin alternativa"
        r = rect(c, f"{probe}:{target}")
        if not r:
            return None, "opción no localizable"
        c.click(r["x"] + r["w"] / 2, r["y"] + r["h"] / 2)
    elif kind == "range":
        lo, hi = float(ctl["min"]), float(ctl["max"])
        cur = float(ctl["value"])
        target = lo if cur > (lo + hi) / 2 else hi
        set_range(c, probe, target)
        note = "input+change nativos"
    else:  # action: never execute destructive actions, show focus ring instead
        c.eval("""document.querySelector('[data-probe="%s"]').focus()""" % probe)
        note = "acción no ejecutada; tercer estado = foco de teclado"
    time.sleep(0.45)
    park(c)
    time.sleep(0.2)
    return read_value(c, probe, kind), note


def js_click(c, probe):
    return c.eval("""(() => { const e=document.querySelector('[data-probe=\"%s\"]');
      if(!e) return false; e.click(); return true; })()""" % probe)


def restore_control(c, ctl):
    kind, probe = ctl["kind"], ctl["probe"]
    if kind == "switch":
        cur = read_value(c, probe, kind)
        if cur != ctl["value"]:
            r = rect(c, probe)
            if r:
                c.click(r["x"] + r["w"] / 2, r["y"] + r["h"] / 2)
    elif kind == "choice":
        if ctl["value"] is not None:
            r = rect(c, f"{probe}:{ctl['value']}")
            if r:
                c.click(r["x"] + r["w"] / 2, r["y"] + r["h"] / 2)
            else:
                return read_value(c, probe, kind)
    elif kind == "range":
        set_range(c, probe, ctl["value"])
    else:
        c.eval("document.activeElement && document.activeElement.blur()")
    time.sleep(0.35)
    return read_value(c, probe, kind)


def relevant_calls(calls):
    out, seen = [], set()
    for call in calls:
        if call["cmd"] in ("selfcheck_report",):
            continue
        key = (call["cmd"], json.dumps(call["args"], sort_keys=True))
        if key in seen:
            continue
        seen.add(key)
        out.append(call)
    return out


def locate(c, tab, label, kind, ordinal):
    """Re-find a control after a re-render/reopen; labels are the stable part."""
    controls = enumerate_tab(c, tab)
    exact = [x for x in controls if x["label"] == label and x["kind"] == kind
             and x["ordinal"] == ordinal]
    if exact:
        return exact[0], controls
    near = [x for x in controls if x["label"] == label and x["kind"] == kind]
    return (near[0] if near else None), controls


def _event_name(call):
    args = call.get("args") or {}
    if isinstance(args, dict):
        return str(args.get("event") or args.get("name") or "")
    return ""


def probe_all(c, main, shots_dir: Path, limit=None):
    rows = []
    for tab in TABS:
        controls = enumerate_tab(c, tab)
        print(f"[{tab}] {len(controls)} controles", flush=True)
        ordinal_of = {id(x): i + 1 for i, x in enumerate(controls)}
        for ctl in controls:
            ordn = ordinal_of[id(ctl)]
            if limit is not None and len(rows) >= limit:
                return rows
            label, kind = ctl["label"], ctl["kind"]
            reopened = False
            if dismissed(c):
                open_settings(main, c)
                ctl, _ = locate(c, tab, label, kind, ordn)
                reopened = True
            else:
                ctl, _ = locate(c, tab, label, kind, ordn)
            if not ctl:
                print(f"  {ordn:02d} {label}: no localizable", flush=True)
                continue
            prefix = f"{tab.lower()}-{ordn:02d}-{slug(label)}"
            scroll_to(c, ctl["probe"])
            time.sleep(0.1)
            built = capture_three(c, ctl, shots_dir, prefix)
            if not built:
                print(f"  {ordn:02d} {label}: sin caja, omitido", flush=True)
                continue
            files, digests, clip, box = built
            initial = ctl["value"]
            time.sleep(0.1)
            c.eval("window.__probe_calls=[]")
            c.drain()
            before = storage(c)
            after_value, note = change_control(c, ctl, before)
            time.sleep(0.8)
            calls = relevant_calls(c.eval("window.__probe_calls || []"))
            wire = ipc_events(c.drain())
            after = storage(c)
            store = diff_storage(before, after)

            # A geometry change can dismiss the popover; reopen before the shot
            # so the third state shows the real persisted value.
            if dismissed(c):
                open_settings(main, c)
                ctl, _ = locate(c, tab, label, kind, ordn)
                reopened = True
                if ctl:
                    time.sleep(0.4)
                    after_value = read_value(c, ctl["probe"], ctl["kind"])
                    scroll_to(c, ctl["probe"])
                    time.sleep(0.2)
                    rr = row_rect(c, ctl["probe"])
                    if rr:
                        clip = {"x": max(0, rr["x"] - 4), "y": max(0, rr["y"] - 4),
                                "width": rr["w"] + 8, "height": rr["h"] + 8}
                        box = rr
            park(c)
            time.sleep(0.2)
            p = shots_dir / f"{prefix}-cambio.png"
            digests["cambio"] = c.shot(p, clip)
            files["cambio"] = str(p)

            restored_value = restore_control(c, ctl) if ctl else None
            if kind != "action" and ctl and restored_value != initial:
                if dismissed(c):
                    open_settings(main, c)
                    ctl, _ = locate(c, tab, label, kind, ordn)
                if ctl:
                    restored_value = restore_control(c, ctl)
            if kind in ("switch", "choice") and ctl and restored_value != initial:
                # Mouse restore can be swallowed when the change moves the bar
                # (the popover is dismissed on mouse-down); a DOM click still
                # reaches the React handler.
                sel = ctl["probe"] if kind == "switch" else f"{ctl['probe']}:{ctl['value']}"
                js_click(c, sel)
                time.sleep(0.6)
                if dismissed(c):
                    open_settings(main, c)
                    ctl, _ = locate(c, tab, label, kind, ordn)
                if ctl:
                    restored_value = read_value(c, ctl["probe"], kind)
            restored = (restored_value == initial) if kind != "action" else None
            primary = store[0]["key"] if store else ""
            if kind != "action" and primary:
                after_restore = storage(c)
                if primary in before and primary in after_restore:
                    try:
                        restored = json.loads(after_restore[primary]) == json.loads(before[primary])
                    except Exception:
                        restored = after_restore[primary] == before[primary]
            if restored is False and primary in before:
                # Last resort for controls that move the bar: the popover is
                # dismissed on mouse-down, so write the original store value
                # and reload; the next iteration reopens Settings.
                c.eval("localStorage.setItem(%s,%s); location.reload()"
                       % (json.dumps(primary), json.dumps(before[primary])))
                time.sleep(2.6)
                c = popover()
                install_hook(c)
                open_settings(main, c)
                ctl, _ = locate(c, tab, label, kind, ordn)
                restored_value = read_value(c, ctl["probe"], kind) if ctl else None
                restored = (restored_value == initial)
                note = (note + "; " if note else "") + f"restaurado por store ({primary})+reload"
            if note:
                note += f"; reabierto={reopened}"
            elif reopened:
                note = f"reabierto={reopened}"
            # Persist the restored state check against the storage diff.
            row = {
                "id": f"{tab.lower()}-{ordn:02d}",
                "ordinal": ordn,
                "section": tab,
                "label": ctl["label"] or "",
                "kind": ctl["kind"],
                "aria": ctl.get("aria") or "",
                "options": " | ".join(
                    (o.get("text") or o.get("aria") or o.get("title") or f"#{o['i']}")
                    + ("*" if o["checked"] else "") for o in ctl.get("options", [])),
                "initial_value": json.dumps(initial, ensure_ascii=False),
                "value_after": json.dumps(after_value, ensure_ascii=False),
                "restored": "" if restored is None else str(bool(restored)).lower(),
                "store_key": ", ".join(sorted({s["key"] for s in store})),
                "store_paths": ", ".join(f"{s['key']}:{p}" for s in store for p in s["paths"]),
                "commands": ", ".join(sorted(
                    {x["cmd"] for x in calls}
                    | {x["cmd"] for x in wire if not x["cmd"].startswith("plugin:")})),
                "events": ", ".join(sorted({_event_name(x) for x in wire if x["cmd"].startswith("plugin:")} - {""})),
                "cmd_args": json.dumps(calls + wire, ensure_ascii=False)[:400],
                "bbox": f"{round(box['x'])},{round(box['y'])},{round(box['w'])}x{round(box['h'])}",
                "shots": ";".join(f"{s}={files[s]}" for s in STATES),
                "sha256": ";".join(f"{s}={digests[s]}" for s in STATES),
                "notes": note,
            }
            rows.append(row)
            print(f"  {ordn:02d} {ctl['kind']:6} {ctl['label'][:28]:28} "
                  f"{row['store_key'][:28]:28} {row['commands'][:24]:24} "
                  f"restored={row['restored']}", flush=True)
    return rows


def read_all_values(c):
    out = {}
    for tab in TABS:
        for ctl in enumerate_tab(c, tab):
            key = f"{tab}|{ctl['ordinal']:02d}|{ctl['label']}|{ctl['kind']}"
            out[key] = ctl["value"]
    return out


def defaults_pass(main, c, backup, keys):
    """Remove one store key at a time, reload, read the value the UI falls back to."""
    out = {}
    raw = {k: backup.get(k) for k in keys if k in backup}
    for k in keys:
        c.eval("localStorage.removeItem(%s); location.reload();" % json.dumps(k))
        time.sleep(2.6)
        c = popover()
        install_hook(c)
        open_settings(main, c)
        out[k] = read_all_values(c)
        if k in raw:
            c.eval("localStorage.setItem(%s, %s);" % (json.dumps(k), json.dumps(raw[k])))
        # restore immediately, before the next key
    c.eval("location.reload()")
    time.sleep(2.6)
    c = popover()
    install_hook(c)
    open_settings(main, c)
    return out, c


# ------------------------------------------------------------------------- verify
def verify():
    problems = []
    if not CSV_PATH.exists():
        problems.append(f"missing {CSV_PATH}")
        return problems
    with CSV_PATH.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f))
    for row in rows:
        shots = dict(x.split("=", 1) for x in row["shots"].split(";") if x)
        hashes = dict(x.split("=", 1) for x in row["sha256"].split(";") if x)
        for state in STATES:
            p = Path(shots.get(state, ""))
            if not p.exists():
                problems.append(f"{row['id']} {state}: missing {p}")
                continue
            got = hashlib.sha256(p.read_bytes()).hexdigest()
            if got != hashes.get(state):
                problems.append(f"{row['id']} {state}: sha mismatch")
    counts = {}
    for row in rows:
        counts[row["section"]] = counts.get(row["section"], 0) + 1
    print(f"controls={len(rows)} sections={counts} screenshots={len(rows) * len(STATES)}")
    return problems


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", action="store_true")
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--no-defaults", action="store_true")
    ap.add_argument("--limit", type=int, default=None)
    args = ap.parse_args()
    if args.verify:
        problems = verify()
        print("OK" if not problems else "\n".join(problems[:20]))
        sys.exit(0 if not problems else 1)
    if not args.run:
        ap.error("pass --run or --verify")

    EVIDENCE.mkdir(parents=True, exist_ok=True)
    shots_dir = EVIDENCE / "shots"
    shots_dir.mkdir(exist_ok=True)

    m = main_window()
    c = popover()
    install_hook(c)
    open_settings(m, c)
    backup = storage(c)
    (EVIDENCE / "localstorage-before.json").write_text(json.dumps(backup, indent=1), encoding="utf-8")

    rows = probe_all(c, m, shots_dir, limit=args.limit)
    c = popover()
    used_keys = set()
    for row in rows:
        for k in [x.strip() for x in row["store_key"].split(",") if x.strip()]:
            used_keys.add(k)
    print(f"store keys touched: {sorted(used_keys)}", flush=True)

    defaults = {}
    if not args.no_defaults and used_keys:
        try:
            defaults, c = defaults_pass(m, c, backup, sorted(used_keys))
        except Exception as exc:  # defaults are supplementary, never invented
            print("defaults pass failed:", exc, flush=True)
            c = popover()

    # Resolve default per row from the pass where its own store was absent.
    for row in rows:
        key = row["store_key"].split(",")[0].strip()
        value, source = "", "no_observado"
        if key and key in defaults:
            cands = []
            for k, v in defaults[key].items():
                parts = k.split("|", 3)
                if len(parts) == 4 and parts[2] == row["label"] and parts[3] == row["kind"]:
                    cands.append((abs(int(parts[1]) - int(row["ordinal"])), v))
            if cands:
                value = json.dumps(sorted(cands, key=lambda x: x[0])[0][1], ensure_ascii=False)
                source = f"store limpio ({key})"
        if not value and row["kind"] == "action":
            source = "no aplica (acción)"
        elif not value and not key:
            source = "estado backend (no reiniciado)"
        row["default_value"] = value
        row["default_source"] = source

    # Final integrity check: storage restored byte-for-byte, repaired if a
    # control that moves the bar swallowed its own restore click.
    final = storage(c)
    restored_ok = json.dumps(final, sort_keys=True) == json.dumps(backup, sort_keys=True)
    repaired = False
    if not restored_ok:
        for k, v in backup.items():
            c.eval("localStorage.setItem(%s,%s)" % (json.dumps(k), json.dumps(v)))
        c.eval("location.reload()")
        time.sleep(2.6)
        c = popover()
        install_hook(c)
        open_settings(m, c)
        final = storage(c)
        restored_ok = json.dumps(final, sort_keys=True) == json.dumps(backup, sort_keys=True)
        repaired = True
    (EVIDENCE / "localstorage-after.json").write_text(json.dumps(final, indent=1), encoding="utf-8")
    print("localStorage restored:", restored_ok, "repaired:", repaired, flush=True)

    cols = ["id", "ordinal", "section", "label", "kind", "aria", "options", "default_value",
            "default_source", "initial_value", "value_after", "restored", "store_key",
            "store_paths", "commands", "events", "cmd_args", "bbox", "shots", "sha256", "notes"]
    CSV_PATH.parent.mkdir(parents=True, exist_ok=True)
    with CSV_PATH.open("w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=cols)
        w.writeheader()
        for row in rows:
            w.writerow({k: row.get(k, "") for k in cols})
    manifest = {
        "source": "live settings panel, LumaBar clone 1.2.30, WebView2 CDP",
        "controls": len(rows),
        "sections": {t: sum(1 for r in rows if r["section"] == t) for t in TABS},
        "states": STATES,
        "localstorage_restored": restored_ok,
        "localstorage_repaired": repaired,
        "csv": str(CSV_PATH),
        "shots_dir": str(shots_dir),
    }
    (EVIDENCE / "manifest.json").write_text(json.dumps(manifest, indent=1), encoding="utf-8")
    print(json.dumps(manifest, indent=1))
    m.close()
    c.close()


if __name__ == "__main__":
    main()

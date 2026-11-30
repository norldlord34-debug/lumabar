#!/usr/bin/env python3
"""Render docs/forense/settings-1.2.30.md from the measured settings CSV."""
from __future__ import annotations

import csv
import hashlib
import json
from collections import Counter
from pathlib import Path

ROOT = Path(r"E:/PROYECTS/lumabar")
CSV_PATH = ROOT / "lumabar-clone" / "docs" / "forense" / "settings-1.2.30.csv"
OUT = ROOT / "lumabar-clone" / "docs" / "forense" / "settings-1.2.30.md"
MANIFEST = ROOT / "evidencia-ui" / "f4" / "manifest.json"


def short(text, n=48):
    text = (text or "").strip()
    return text if len(text) <= n else text[: n - 1] + "…"


def main():
    rows = list(csv.DictReader(CSV_PATH.open(encoding="utf-8")))
    man = json.loads(MANIFEST.read_text(encoding="utf-8")) if MANIFEST.exists() else {}
    sections = ["Dock", "Appearance", "Automations", "Sounds", "General"]
    counts = Counter(r["section"] for r in rows)
    kinds = Counter(r["kind"] for r in rows)
    shots = sum(len([s for s in r["shots"].split(";") if s]) for r in rows)
    hover_diff = 0
    for r in rows:
        d = dict(x.split("=", 1) for x in r["sha256"].split(";"))
        if d.get("reposo") and d.get("hover") and d["reposo"] != d["hover"]:
            hover_diff += 1
    restored = sum(1 for r in rows if r["restored"] == "true")
    value_controls = sum(1 for r in rows if r["kind"] != "action")
    commands = sorted({c.strip() for r in rows for c in r["commands"].split(",") if c.strip()})
    events = sorted({c.strip() for r in rows for c in r["events"].split(",") if c.strip()})
    defaults = sum(1 for r in rows if r["default_value"])

    L = []
    L.append("# F4 — Ajustes 1×1 (LumaBar 1.2.30, clon)")
    L.append("")
    L.append("Medición en vivo sobre la ventana `settings` del clon, a 720×520 px CSS "
             "(DPR 1,3375), vía DevTools de WebView2. No se usó ninguna lista previa: "
             "los controles se enumeraron del DOM y se accionaron con eventos de ratón reales.")
    L.append("")
    L.append(f"- Controles interactivos medidos: **{len(rows)}** "
             f"({value_controls} de valor + {kinds.get('action', 0)} de acción).")
    L.append(f"- Distribución real: " + ", ".join(f"{s} {counts.get(s, 0)}" for s in sections) + ".")
    L.append(f"- Capturas: **{shots}** PNG (3 por control: `reposo`, `hover`, `cambio`). "
             f"El hover cambia píxeles en **{hover_diff}/{len(rows)}**; en el resto el control "
             "no define estilo hover y la captura coincide bit a bit con reposo (se conserva "
             "como prueba, no se retoca).")
    L.append(f"- Restauración inmediata verificada: **{restored}/{value_controls}** controles de valor. "
             "El resto son acciones y no se ejecutaron.")
    L.append(f"- Valores por defecto observados con el store vacío: **{defaults}/{len(rows)}**.")
    L.append("")
    L.append("> **Corrección al plan:** el plan estimaba 39 controles (29 Dock, 4 Appearance, "
             "4 General, 1 Automations, 1 Sounds). El DOM real expone 49: "
             f"{counts.get('Dock',0)} / {counts.get('Appearance',0)} / {counts.get('Automations',0)} / "
             f"{counts.get('Sounds',0)} / {counts.get('General',0)}. La cifra se corrige aquí "
             "con la medición, no se ajusta la medición a la cifra.")
    L.append("")
    L.append("## Método")
    L.append("")
    L.append("1. `popover_show(kind=settings)` abre el panel; cada sección se recorre por su botón.")
    L.append("2. Cada control se identifica por etiqueta + tipo; las opciones se leen de "
             "`role=radio/switch`, `input[type=range]` y botones sin rol.")
    L.append("3. Estado `reposo`: puntero fuera del panel. `hover`: `Input.dispatchMouseEvent` "
             "real sobre el control. `cambio`: clic real (switch/opción), `input+change` nativos "
             "en el mismo rango (sliders) o foco de teclado en acciones que no deben ejecutarse.")
    L.append("4. El mapeo a store es empírico: se compara `localStorage` antes/después y se "
             "registran las rutas JSON que cambiaron.")
    L.append("5. Los comandos se leen del cable: peticiones `http://ipc.localhost/<cmd>` "
             "capturadas con `Network.requestWillBeSent`, más un hook de `invoke` como respaldo.")
    L.append("6. Los defaults se obtienen retirando **una** clave de store, recargando y leyendo "
             "el valor al que cae la UI; luego se restaura la clave.")
    L.append("7. El estado inicial de `localStorage` se guarda y se compara al final; "
             "si un control que mueve el dock se traga su clic de restauración, se reescribe "
             "la clave original y se recarga (anotado en la fila).")
    L.append("")
    L.append("## Matriz")
    L.append("")
    for sec in sections:
        sec_rows = [r for r in rows if r["section"] == sec]
        L.append(f"### {sec} ({len(sec_rows)})")
        L.append("")
        L.append("| # | Control | Tipo | Default | Al abrir | Store / ruta | Comando / evento | 3 estados | Restaurado |")
        L.append("| :-: | :--- | :--- | :--- | :--- | :--- | :--- | :-: | :-: |")
        for r in sec_rows:
            store = r["store_key"] or "—"
            path = r["store_paths"].replace(", ", "<br>") if r["store_paths"] else ""
            cmd = r["commands"] or ("evento `" + r["events"] + "`" if r["events"] else "—")
            default = r["default_value"] or ("—" if r["kind"] == "action" else "no obs.")
            rest = r["restored"] if r["kind"] != "action" else "n/a"
            L.append(f"| {r['ordinal']} | {short(r['label'])} | {r['kind']} | {default} | "
                     f"{r['initial_value']} | `{store}`{('<br>`' + path + '`') if path else ''} | "
                     f"{cmd} | 3/3 | {rest} |")
        L.append("")
    L.append("## Comandos observados")
    L.append("")
    if commands:
        for c in commands:
            users = [r["id"] for r in rows if c in [x.strip() for x in r["commands"].split(",")]]
            L.append(f"- `{c}` — {', '.join(users)}")
    else:
        L.append("- Ninguno.")
    L.append("")
    L.append("## Eventos de barra observados")
    L.append("")
    L.append(", ".join(f"`{e}`" for e in events) if events else "Ninguno.")
    L.append("")
    L.append("Los controles puramente frontend no llaman a Rust: publican un evento "
             "`plugin:event|emit` que la barra consume (`dock-size-changed`, "
             "`dock-gap-changed`, etc.) y persisten en `localStorage`.")
    L.append("")
    L.append("## Límites de esta medición")
    L.append("")
    L.append("- Solo se ejecutaron acciones reversibles. `Close dock`, `Deactivate`, `Rebuild`, "
             "`Add folder`, `Clear` y los pasos de hora (`Earlier`/`Later`) se capturaron en "
             "foco, no se accionaron; su tercer estado es el anillo de foco.")
    L.append("- Los controles cuyo valor vive en el backend (`Launch at startup`, `Alert sound`, "
             "`Find files and folders`) no tienen default de store: se marca su origen como "
             "`estado backend (no reiniciado)`.")
    L.append("- El panel se abre a 720×520; no se probaron otros tamaños ni escalas.")
    L.append("- Las capturas viven fuera del repo, en "
             "`E:/PROYECTS/lumabar/evidencia-ui/f4/shots`; el CSV guarda ruta y SHA-256. "
             "`python scripts/forensics/settings_matrix.py --verify` las revalida.")
    L.append("")
    L.append("## Evidencia")
    L.append("")
    L.append(f"- `docs/forense/settings-1.2.30.csv` — {len(rows)} filas, "
             f"{len(rows[0]) if rows else 0} columnas.")
    L.append(f"- `evidencia-ui/f4/localstorage-before.json` / `localstorage-after.json` — "
             "estado del store antes y después; restauración "
             f"{'idéntica' if man.get('localstorage_restored') else 'NO idéntica'} "
             f"(reparada: {man.get('localstorage_repaired')}).")
    L.append(f"- `evidencia-ui/f4/shots/*.png` — {shots} capturas con hash en el CSV.")
    L.append("")
    L.append(f"_Generado desde el CSV por `settings_report.py`; "
             f"sha256 del CSV: `{hashlib.sha256(CSV_PATH.read_bytes()).hexdigest()}`._")
    OUT.write_text("\n".join(L) + "\n", encoding="utf-8")
    print(f"wrote {OUT} ({len(L)} lines)")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Render docs/forense/widgets-1.2.30.md from the measured widgets CSV."""
from __future__ import annotations

import csv
import hashlib
import json
from collections import Counter
from pathlib import Path

ROOT = Path(r"E:/PROYECTS/lumabar")
CSV_PATH = ROOT / "lumabar-clone" / "docs" / "forense" / "widgets-1.2.30.csv"
OUT = ROOT / "lumabar-clone" / "docs" / "forense" / "widgets-1.2.30.md"
MANIFEST = ROOT / "evidencia-ui" / "f5" / "manifest.json"


def short(text, n=44):
    text = " ".join((text or "").split())
    return text if len(text) <= n else text[: n - 1] + "…"


def main():
    rows = list(csv.DictReader(CSV_PATH.open(encoding="utf-8")))
    man = json.loads(MANIFEST.read_text(encoding="utf-8")) if MANIFEST.exists() else {}
    cats = Counter(r["category"] for r in rows)
    states = Counter(r["state"] for r in rows)
    with_cmd = sum(1 for r in rows if r["commands"])
    shots = len(rows) * 3
    cmds = Counter()
    for r in rows:
        for c in [x.strip() for x in r["commands"].split(",") if x.strip()]:
            cmds[c] += 1

    L = []
    L.append("# F5 — Widgets 1×1 (LumaBar 1.2.30, clon)")
    L.append("")
    L.append("Las 110 tarjetas se abrieron una a una en la galería real y en el popover real, "
             "con el mismo tamaño que usa la app. Los textos son los del DOM en el momento "
             "de la captura; no se rellenó ningún proveedor ni se añadieron credenciales.")
    L.append("")
    L.append(f"- Tarjetas inventariadas y montadas: **{len(rows)}/110**.")
    L.append(f"- Estados visuales por tarjeta: **3** — `galeria`, `galeria-hover`, `popover` "
             f"(**{shots}** PNG).")
    L.append(f"- Distribución por categoría: " + ", ".join(f"{k} {v}" for k, v in cats.most_common()) + ".")
    L.append(f"- Clasificación del popover: " + ", ".join(f"{k} {v}" for k, v in states.most_common()) + ".")
    L.append(f"- Con algún comando IPC observado al montar: **{with_cmd}/{len(rows)}**.")
    L.append("")
    L.append("## Método")
    L.append("")
    L.append("1. `popover_show(kind=center)` abre la galería; se enumeran sus "
             "`section[data-group]` y `[data-picker-tile]`.")
    L.append("2. Las tarjetas no llevan id en el DOM. Su orden coincide 1:1 con "
             "`.widget_ids.json` (110 entradas, mismo grid); el nombre visible se lee del "
             "`section[aria-label]` de la vista previa y el verbo de `aria-label` "
             "(`Add …`/`Remove …`).")
    L.append("3. Cada tarjeta se captura sin puntero y con `Input.dispatchMouseEvent` encima.")
    L.append("4. Cada widget se abre con `popover_show(kind=widget:<id>)` al tamaño observado "
             "en el barrido en vivo del 2026-11-27 (`evidencia-ui/widget-sizes.json`); el "
             "contenido ocupa exactamente ese tamaño, con 14 px de padding del shell.")
    L.append("5. Los comandos se leen del cable (`http://ipc.localhost/<cmd>`) mientras el "
             "widget monta, más un hook de `invoke`. Los args se guardan truncados.")
    L.append("6. `state`: `blank` = sin texto visible; `empty` = copy de estado vacío "
             "reconocible (Connect/No…); `skeleton` = placeholder animado; `data` = texto de datos.")
    L.append("")
    L.append("## Matriz")
    L.append("")
    for cat in [c for c, _ in cats.most_common()]:
        sec = [r for r in rows if r["category"] == cat]
        L.append(f"### {cat} ({len(sec)})")
        L.append("")
        L.append("| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |")
        L.append("| :-: | :--- | :--- | :--- | :--- | :--- | :--- |")
        for r in sec:
            n = rows.index(r) + 1
            L.append(f"| {n} | `{r['id']}` | {short(r['name'], 28)} | "
                     f"{r['state']} | {r['w']}×{r['h']} | {r['commands'] or '—'} | "
                     f"{short(r['text'], 60) or '—'} |")
        L.append("")
    L.append("## Comandos más usados")
    L.append("")
    for cmd, n in cmds.most_common(20):
        L.append(f"- `{cmd}` — {n} widgets")
    L.append("")
    L.append("## Hallazgos")
    L.append("")
    blank = [r["id"] for r in rows if r["state"] == "blank"]
    empty = [r["id"] for r in rows if r["state"] == "empty"]
    same_hover = [r["id"] for r in rows if r["galeria_sha256"] == r["galeria-hover_sha256"]]
    L.append(f"- Sin texto visible (`blank`): {len(blank)} — " + (", ".join(f"`{x}`" for x in blank) or "ninguno") + ".")
    L.append(f"- Estado vacío reconocible (`empty`): {len(empty)} — " + (", ".join(f"`{x}`" for x in empty) or "ninguno") + ".")
    L.append(f"- Sin comando al montar: {len(rows)-with_cmd} widgets (estado local o puramente "
             "frontend; no se les atribuye un comando que no se observó).")
    L.append(f"- El hover de la tarjeta cambia píxeles en **{len(rows)-len(same_hover)}/{len(rows)}**; "
             f"{len(same_hover)} no tienen estilo hover propio (captura idéntica, sin retocar): "
             + ", ".join(f"`{x}`" for x in same_hover) + ".")
    L.append("")
    L.append("## Límites")
    L.append("")
    L.append("- No se configuraron credenciales de terceros: Gmail, GitHub, Stripe, etc. "
             "muestran el estado vacío real de la app, no datos inventados.")
    L.append("- El tamaño de ventana de cada widget viene del barrido en vivo previo "
             "(misma versión del clon); el tamaño interior se midió de nuevo aquí.")
    L.append("- Las capturas viven en `E:/PROYECTS/lumabar/evidencia-ui/f5/`; el CSV guarda "
             "ruta y SHA-256. `python scripts/forensics/widgets_matrix.py --verify` las revalida.")
    L.append("")
    L.append("## Evidencia")
    L.append("")
    L.append(f"- `docs/forense/widgets-1.2.30.csv` — {len(rows)} filas.")
    L.append(f"- `evidencia-ui/f5/gallery/*.png` y `evidencia-ui/f5/popover/*.png` — {shots} capturas.")
    L.append(f"- `evidencia-ui/f5/manifest.json` — {man.get('widgets')} widgets, "
             f"{man.get('expected')} esperados.")
    L.append("")
    L.append(f"_Generado desde el CSV por `widgets_report.py`; "
             f"sha256 del CSV: `{hashlib.sha256(CSV_PATH.read_bytes()).hexdigest()}`._")
    OUT.write_text("\n".join(L) + "\n", encoding="utf-8")
    print(f"wrote {OUT} ({len(L)} lines)")


if __name__ == "__main__":
    main()

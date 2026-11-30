#!/usr/bin/env python3
"""Render ``docs/forense/backend-tricks.md`` from ``msi_matrix.csv`` (F6).

The matrix is the only input: nothing here re-reads an installer, so the report
cannot drift from the audit that produced it. For every marker the report shows
the first version that carries it, and the full 42-row presence table so an
indicator removed in a later build is visible instead of averaged away.
"""

from __future__ import annotations

import argparse
import csv
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CSV = ROOT / "docs" / "forense" / "msi_matrix.csv"
DEFAULT_MD = ROOT / "docs" / "forense" / "backend-tricks.md"

# Mirrors MARKERS in msi_matrix.py: column -> (literal, reading).
MARKERS: list[tuple[str, str, str]] = [
    ("state_vscdb", "state.vscdb", "Base de estado de VS Code / Cursor"),
    ("cursor_token", "WorkosCursorSessionToken", "Token de sesión de Cursor"),
    ("os_crypt", "os_crypt", "Blob cifrado de Chromium"),
    ("crypt_unprotect", "CryptUnprotectData", "Descifrado DPAPI del usuario"),
    ("set_windows_hook", "SetWindowsHookEx", "Registro de hook global"),
    ("wh_keyboard_ll", "WH_KEYBOARD_LL", "Hook de teclado de bajo nivel (literal)"),
    ("claude_ua", "claude-code/2.0.0", "User-Agent suplantado"),
    ("anthropic_api", "api.anthropic.com", "Destino de la suplantación"),
    ("license_host", "license.lumabar.xyz", "Licencia / telemetría del autor"),
    ("ask_host", "ask.lumabar.xyz", "Servicio de consultas del autor"),
    ("web3forms", "api.web3forms.com", "Relay de feedback"),
    ("vercel_blob", "blob.vercel-storage.com", "Subida de feedback a Vercel Blob"),
]


def load(path: Path) -> list[dict[str, str]]:
    with path.open(encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


def present_in_exe(row: dict[str, str], column: str) -> bool:
    return row.get(column) == "1"


def present_in_bundle(row: dict[str, str], column: str) -> bool:
    return column in (row.get("js_markers") or "").split()


def cell(row: dict[str, str], column: str) -> str:
    exe = present_in_exe(row, column)
    js = present_in_bundle(row, column)
    if exe and js:
        return "exe+js"
    if exe:
        return "exe"
    if js:
        return "js"
    return "·"


def first(rows: list[dict[str, str]], column: str) -> str:
    for row in rows:
        if present_in_exe(row, column) or present_in_bundle(row, column):
            return row["version"]
    return "—"


def render(rows: list[dict[str, str]], source: Path) -> str:
    rows = sorted(rows, key=lambda row: tuple(int(part) for part in row["version"].split(".")))
    firsts = {column: first(rows, column) for column, _, _ in MARKERS}
    still = {column: present_in_exe(rows[-1], column) or present_in_bundle(rows[-1], column) for column, _, _ in MARKERS}

    lines: list[str] = []
    lines.append("# Trucos del backend por versión (F6)\n")
    lines.append(
        "Generado desde `" + source.relative_to(ROOT).as_posix() + "` con "
        "`python scripts/forensics/tricks_report.py`. No se ejecutó ningún binario: "
        "cada fila sale de extraer el `.exe` del MSI, hashearlo y buscar los literales "
        "en sus bytes y en el bundle JS que lleva embebido.\n"
    )
    lines.append(
        "`exe` = el literal está en el ejecutable; `js` = solo aparece en el bundle "
        "descomprimido; `exe+js` = en ambos; `·` = ausente. La columna «desde» es la "
        "primera versión de la suite que lo contiene.\n"
    )

    lines.append("\n## Primera aparición y estado en 1.2.30\n")
    lines.append("| Indicador | Literal | Lectura | Desde | En 1.2.30 |")
    lines.append("| :--- | :--- | :--- | ---: | :--- |")
    for column, literal, reading in MARKERS:
        state = "presente" if still[column] else "ausente"
        lines.append(f"| `{column}` | `{literal}` | {reading} | **{firsts[column]}** | {state} |")

    lines.append("\n## Matriz completa (42 versiones)\n")
    header = "| Versión | " + " | ".join(column for column, _, _ in MARKERS) + " |"
    lines.append(header)
    lines.append("| :--- | " + " | ".join(":---:" for _ in MARKERS) + " |")
    for row in rows:
        cells = " | ".join(cell(row, column) for column, _, _ in MARKERS)
        lines.append(f"| {row['version']} | {cells} |")

    lines.append("\n## Hosts que declara el frontend\n")
    lines.append(
        "Hosts `https://` distintos encontrados en el bundle principal de cada versión. "
        "Sirven para fechar la aparición de los servicios del autor en la UI, no para "
        "afirmar qué hace el backend con ellos.\n"
    )
    lines.append("| Versión | Hosts |")
    lines.append("| :--- | :--- |")
    for row in rows:
        hosts = (row.get("js_hosts") or "").replace(";", ", ")
        lines.append(f"| {row['version']} | {hosts or '·'} |")

    lines.append("\n## Lo que el clon no reproduce\n")
    lines.append(
        "Ninguna de estas rutas existe en `lumabar-clone`: `tests/no_mocks.rs` falla el build "
        "si reaparecen los marcadores prohibidos, y el backend no lee credenciales de terceros, "
        "no instala hooks globales, no suplanta el User-Agent de Claude y no llama a los "
        "servicios del autor. La matriz existe para demostrar qué se dejó fuera y desde cuándo "
        "el original lo tenía.\n"
    )
    lines.append(
        "Cuando un indicador aparece en la tabla pero no en el `.exe` de 1.2.30, el literal vive "
        "solo en el bundle: es la UI la que nombra el servicio, y el binario lo consume por "
        "parámetro. Esa distinción está en la columna de cada fila.\n"
    )
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--csv", type=Path, default=DEFAULT_CSV)
    parser.add_argument("--out", type=Path, default=DEFAULT_MD)
    args = parser.parse_args()
    if not args.csv.exists():
        print(f"no matrix at {args.csv}: run msi_matrix.py first")
        return 1
    rows = load(args.csv)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(render(rows, args.csv), encoding="utf-8")
    print(f"wrote {args.out.relative_to(ROOT).as_posix()} ({len(rows)} versions)")
    return 0


if __name__ == "__main__":
    sys.exit(main())

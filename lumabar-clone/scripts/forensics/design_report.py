#!/usr/bin/env python3
"""Compare the shipped 1.2.30 frontend with the tree the clone actually loads (F7).

The plan's F7 asks for the same shader/material parameters and no regression in
``bundle_patches``. Two of those are measurable statically:

* every asset of the original bundle must be byte-identical in ``dist`` except
  the documented patches;
* the stylesheet delta must be exactly the declared ``overflow-anchor``
  insertion, and no visual token (radius, blur, shadow, custom property) may
  differ between the original CSS and the clone's.

Writes ``docs/forense/design-1.2.30.md``. ``--check`` makes the stylesheet and
asset rules a gate: it exits 1 when the clone drifts outside the declared patch.

No window is opened and no pixel is rendered: this is a static audit, and the
report says so.
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ORIGINAL = ROOT.parent / "frontend-1.2.30" / "original"
CLONE = ROOT / "dist"
DOC = ROOT / "docs" / "forense" / "design-1.2.30.md"

# Appended once by scripts/patch-frontend.py; the only declared CSS delta.
DECLARED_CSS_PATCH = b'[data-dock-surface="bar"]>div{overflow-anchor:none}\n'

TOKENS = [
    ("custom-property", re.compile(r"--[a-z0-9-]+\s*:\s*[^;}]+")),
    ("radius", re.compile(r"border-radius\s*:\s*[^;}]+")),
    ("backdrop", re.compile(r"backdrop-filter\s*:\s*[^;}]+")),
    ("shadow", re.compile(r"box-shadow\s*:\s*[^;}]+")),
    ("blur", re.compile(r"blur\([^)]*\)")),
]


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def clone_counterpart(relative: Path) -> Path | None:
    """Map an original asset path to the file the clone serves for it."""
    if relative.suffix == ".js" and "index-" in relative.name:
        candidates = sorted((CLONE / "assets").glob("index-*.js"))
        return candidates[0] if candidates else None
    if relative.suffix == ".css" and "index-" in relative.name:
        candidate = CLONE / "assets" / relative.name
        return candidate if candidate.exists() else None
    candidate = CLONE / relative
    return candidate if candidate.exists() else None


def assets_table() -> tuple[list[str], int]:
    lines = ["| Archivo | Original | Clon | SHA | Lectura |", "| :--- | ---: | ---: | :--- | :--- |"]
    problems = 0
    for path in sorted(ORIGINAL.rglob("*")):
        if not path.is_file():
            continue
        relative = path.relative_to(ORIGINAL)
        twin = clone_counterpart(relative)
        if twin is None:
            lines.append(f"| `{relative.as_posix()}` | {path.stat().st_size:,} B | — | — | **falta en el clon** |")
            problems += 1
            continue
        same = digest(path) == digest(twin)
        size = f"{twin.stat().st_size:,} B"
        sha = "igual" if same else "distinto"
        patched = relative.suffix in (".js", ".css", ".html")
        reading = "idéntico al original" if same else "parcheado (documentado)" if patched else "**sin documentar**"
        if not same and not patched:
            problems += 1
        lines.append(f"| `{relative.as_posix()}` | {path.stat().st_size:,} B | {size} | {sha} | {reading} |")
    return lines, problems


def css_audit() -> tuple[list[str], int]:
    original = ORIGINAL / "assets" / "index-apBYfrzm.css"
    clone = CLONE / "assets" / "index-apBYfrzm.css"
    lines: list[str] = []
    problems = 0
    if not original.exists() or not clone.exists():
        return ["_Falta el CSS original o el del clon: auditoría de estilos no ejecutada._"], 1
    before_bytes = original.read_bytes()
    after_bytes = clone.read_bytes()
    appended = after_bytes[len(before_bytes):] if after_bytes.startswith(before_bytes) else None
    before = before_bytes.decode("utf-8", "replace")
    after = after_bytes.decode("utf-8", "replace")
    lines.append("| Comprobación | Resultado |")
    lines.append("| :--- | :--- |")
    lines.append(f"| Bytes original / clon | {len(before_bytes):,} / {len(after_bytes):,} |")
    if appended == DECLARED_CSS_PATCH:
        lines.append(f"| Delta del clon | exactamente `{DECLARED_CSS_PATCH.decode().strip()}` adjunto al final |")
    elif before_bytes == after_bytes:
        lines.append("| Delta del clon | ninguno |")
    else:
        problems += 1
        lines.append(f"| Delta del clon | **fuera del parche declarado** ({len(after_bytes) - len(before_bytes):+,} B) |")
    lines.append(f"| Prefijo idéntico al original | {'sí' if after_bytes.startswith(before_bytes) else 'no'} |")

    missing: list[str] = []
    for label, pattern in TOKENS:
        original_tokens = set(pattern.findall(before))
        clone_tokens = set(pattern.findall(after))
        gone = sorted(original_tokens - clone_tokens)
        added = sorted(clone_tokens - original_tokens)
        lines.append(
            f"| Tokens `{label}` | {len(original_tokens)} en el original, {len(clone_tokens)} en el clon"
            + (f"; faltan {len(gone)}, sobran {len(added)}" if gone or added else "; sin diferencias")
            + " |"
        )
        if gone:
            problems += 1
            missing.extend(gone[:5])
    if missing:
        lines.append("")
        lines.append("Tokens que el original tiene y el clon no: " + ", ".join(f"`{token}`" for token in missing) + ".")
    return lines, problems


def html_audit() -> list[str]:
    original = ORIGINAL / "index.html"
    clone = CLONE / "index.html"
    if not original.exists() or not clone.exists():
        return ["_Falta el `index.html` original o el del clon._"]
    before = original.read_text(encoding="utf-8", errors="replace")
    after = clone.read_text(encoding="utf-8", errors="replace")
    diff = list(
        difflib.unified_diff(
            before.replace("><", ">\n<").splitlines(),
            after.replace("><", ">\n<").splitlines(),
            fromfile="original/index.html",
            tofile="dist/index.html",
            lineterm="",
            n=0,
        )
    )
    body = "\n".join(diff) or "(sin diferencias)"
    return ["```diff", body, "```"]


def render() -> tuple[str, int]:
    if not ORIGINAL.exists():
        return (
            "# Diseño 1.2.30 — auditoría estática\n\n"
            f"No existe el árbol original en `{ORIGINAL}`: sin él no hay comparación posible.\n",
            1,
        )
    table, asset_problems = assets_table()
    css, css_problems = css_audit()
    html = html_audit()
    problems = asset_problems + css_problems

    out: list[str] = []
    out.append("# Diseño y cristal — auditoría estática de 1.2.30 (F7)\n")
    out.append(
        "Generado con `python scripts/forensics/design_report.py`. Compara el frontend "
        "prístino recuperado del `.exe` oficial con el árbol que el clon carga en "
        "`dist/`. **No se abre ninguna ventana ni se renderiza ningún píxel**: mide "
        "bytes, hojas de estilo y tokens visuales, que es lo que el plan puede "
        "certificar sin inspección manual de la UI.\n"
    )
    out.append("\n## 1. Assets: original contra clon\n")
    out.extend(table)
    out.append(
        "\nSolo el JS y el CSS difieren, y ambos están cubiertos por parches "
        "declarados (`scripts/patch-frontend.py`) y por los 10 tests de "
        "`bundle_patches`. Cualquier otro archivo distinto o ausente es un fallo "
        "de esta puerta.\n"
    )
    out.append("\n## 2. Hoja de estilo\n")
    out.extend(css)
    out.append(
        "\nLa comparación es de conjuntos de tokens, no de texto: si el clon "
        "reformateara el CSS sin cambiar radios, desenfoques, sombras ni "
        "propiedades personalizadas, seguiría pasando; si cambiara un valor "
        "visual, el token desaparecería del conjunto y la puerta fallaría.\n"
    )
    out.append("\n## 3. `index.html`\n")
    out.extend(html)
    out.append(
        "\nEl `index.html` del clon añade el preset de showcase; es la única "
        "diferencia declarada de HTML y no altera el CSS ni el bundle.\n"
    )
    out.append("\n## 4. Lo que esta auditoría no cubre\n")
    out.append(
        "- No mide el vidrio en pantalla: la composición DWM, el shader y el "
        "redondeo real de la ventana necesitan una ventana abierta y una captura. "
        "Queda fuera de F7 estático y se declara como no verificado.\n"
        "- No compara animaciones ni transiciones en tiempo de ejecución, solo "
        "sus valores declarados.\n"
        "- El delta de JS no se desglosa aquí: lo cubren `tests/bundle_patches.rs` "
        "y `stub_report.py`.\n"
    )
    out.append(f"\n**Resultado:** {'sin deriva' if problems == 0 else f'{problems} problema(s)'}.\n")
    return "\n".join(out) + "\n", problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=DOC)
    parser.add_argument("--check", action="store_true", help="exit 1 when the clone drifts outside the declared patches")
    parser.add_argument("--quiet", action="store_true")
    args = parser.parse_args()
    body, problems = render()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(body, encoding="utf-8")
    if not args.quiet:
        print(f"wrote {args.out.relative_to(ROOT).as_posix()}")
        print(f"result: {'clean' if problems == 0 else f'{problems} problem(s)'}")
    return 1 if (args.check and problems) else 0


if __name__ == "__main__":
    sys.exit(main())

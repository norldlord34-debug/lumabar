#!/usr/bin/env python3
"""Measure the Tauri command surface of the shipped frontend against the backend.

The webview calls every backend entry point as ``I(`name`, payload)``. This
script extracts those names from the bundle and compares them with the command
names the Rust side actually routes:

* ``src/commands.rs``  match arms, including multi-line ``"a" | "b" =>`` chains;
* ``src/lib.rs``       raw-IPC handlers written as ``cmd == "name"``.

Exits 1 when a frontend command has no handler, so it can be used as a gate.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

CALL = re.compile(r"I\(`([A-Za-z0-9_]+)`")
SLUG = re.compile(r'"([a-z0-9_]+)"')
RAW = re.compile(r'cmd\s*==\s*"([a-z0-9_]+)"')


def default_bundle(root: Path) -> Path:
    assets = root / "dist" / "assets"
    exact = assets / "index-DTrS_vj5.js"
    if exact.exists():
        return exact
    candidates = sorted(assets.glob("index-*.js"), key=lambda p: p.stat().st_size)
    if not candidates:
        raise SystemExit(f"no index-*.js bundle under {assets}")
    return candidates[-1]


def bundle_commands(path: Path) -> list[str]:
    text = path.read_text(encoding="utf-8", errors="replace")
    return sorted(set(CALL.findall(text)))


def rust_handled(paths: list[Path]) -> set[str]:
    handled: set[str] = set()
    for path in paths:
        text = path.read_text(encoding="utf-8", errors="replace")
        # Accumulate lines until an arm's `=>`: alternations may span lines.
        chunk: list[str] = []
        for line in text.splitlines():
            chunk.append(line)
            if "=>" in line:
                handled.update(SLUG.findall(" ".join(chunk)))
                chunk.clear()
        # Raw IPC handlers compare the command name directly.
        handled.update(RAW.findall(text))
    return handled


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--bundle", type=Path, default=None)
    parser.add_argument("--json", action="store_true", help="print a machine-readable report")
    args = parser.parse_args()

    root = args.root.resolve()
    bundle = args.bundle or default_bundle(root)
    commands = bundle_commands(bundle)
    handled = rust_handled([root / "src-tauri" / "src" / "commands.rs", root / "src-tauri" / "src" / "lib.rs"])
    missing = [name for name in commands if name not in handled]

    if args.json:
        print(json.dumps({
            "bundle": str(bundle),
            "commands": len(commands),
            "handled": len(commands) - len(missing),
            "missing": missing,
        }, indent=2))
    else:
        print(f"bundle:   {bundle}")
        print(f"commands: {len(commands)}")
        print(f"handled:  {len(commands) - len(missing)}")
        print(f"missing:  {len(missing)}")
        for name in missing:
            print(f"  - {name}")

    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())

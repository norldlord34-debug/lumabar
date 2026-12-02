#!/usr/bin/env python3
"""Report query commands that answer with a silent empty (plan F1).

No query command may return ``[]`` or ``null`` when the cause is "not
implemented" or "not configured": the widget then paints a fake zero instead of
its explicit state. This script classifies every match arm of
``src-tauri/src/commands.rs`` whose body is literally ``serde_json::json!([])``
or ``serde_json::Value::Null``.

The declared budget lives in ``stub-budget.json`` next to this script.
``src-tauri/tests/stub_budget.rs`` recomputes the same set and fails the build
when the two differ, so a new stub cannot appear silently and a fixed one cannot
stay listed.

Usage:
    python scripts/forensics/stub_report.py
    python scripts/forensics/stub_report.py --json
    python scripts/forensics/stub_report.py --write-budget
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

SLUG = re.compile(r'"([a-z0-9_]+)"')
# A match pattern made only of quoted slugs and `|`: `"a" | "b"`, `| "c"`.
# JSON object keys and nested `None =>` arms do not survive this shape.
PATTERN = re.compile(r'^\|?"[a-z0-9_]+"(?:\|"[a-z0-9_]+")*\|?$')
LITERALS = {
    "serde_json::json!([])": "[]",
    "serde_json::Value::Null": "null",
}


def default_commands(root: Path) -> Path:
    return root / "src-tauri" / "src" / "commands.rs"


def default_budget(root: Path) -> Path:
    return root / "scripts" / "forensics" / "stub-budget.json"


def compact(text: str) -> str:
    return re.sub(r"\s+", "", text)


def silent_stubs(path: Path) -> dict[str, str]:
    """command name -> the literal empty it returns."""
    out: dict[str, str] = {}
    # Pattern fragments of an alternation whose `=>` is on a later line.
    pending: list[str] = []
    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    for index, line in enumerate(lines):
        if "=>" not in line:
            fragment = compact(line)
            if fragment and PATTERN.match(fragment):
                pending.append(line)
            else:
                pending = []
            continue

        head, _, tail = line.partition("=>")
        candidate = "".join(pending) + head
        pending = []
        body = compact(tail.split("//")[0]).rstrip(",")
        if body == "{":
            # rustfmt expands `=> { literal }` into three lines. Keep
            # classifying the literal so a fixed stub cannot stay budgeted.
            for look in lines[index + 1 : index + 4]:
                inner = compact(look.split("//")[0]).rstrip(",")
                if inner in LITERALS:
                    body = inner
                    break
                if inner == "}":
                    break
        literal = LITERALS.get(body)
        if literal is None or not PATTERN.match(compact(candidate)):
            continue
        for name in SLUG.findall(candidate):
            out[name] = literal
    return out


def load_budget(path: Path) -> set[str]:
    if not path.exists():
        return set()
    data = json.loads(path.read_text(encoding="utf-8"))
    return set(data.get("allowed", []))


def write_budget(path: Path, commands: list[str]) -> None:
    payload = {
        "note": (
            "Commands whose match arm still answers with a literal empty. "
            "F1 of the plan: this list may only shrink. Regenerate with "
            "python scripts/forensics/stub_report.py --write-budget"
        ),
        "allowed": commands,
    }
    path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--commands", type=Path, default=None)
    parser.add_argument("--budget", type=Path, default=None)
    parser.add_argument("--json", action="store_true", help="print a machine-readable report")
    parser.add_argument(
        "--write-budget",
        action="store_true",
        help="rewrite the budget from the current tree (use after fixing a stub)",
    )
    args = parser.parse_args()

    root = args.root.resolve()
    commands_path = args.commands or default_commands(root)
    budget_path = args.budget or default_budget(root)

    stubs = silent_stubs(commands_path)
    if args.write_budget:
        write_budget(budget_path, sorted(stubs))
        print(f"wrote {len(stubs)} commands to {budget_path}")
        return 0

    allowed = load_budget(budget_path)
    names = set(stubs)
    new = sorted(names - allowed)
    fixed = sorted(allowed - names)

    if args.json:
        print(json.dumps(
            {
                "commands": str(commands_path),
                "budget": str(budget_path),
                "silent": {name: stubs[name] for name in sorted(names)},
                "new": new,
                "fixed": fixed,
            },
            indent=2,
        ))
    else:
        print(f"silent empties: {len(names)}")
        for name in sorted(names):
            marker = "NEW" if name in new else "   "
            print(f"  [{marker}] {name} -> {stubs[name]}")
        if new:
            print(f"\n{len(new)} silent stub(s) not in the budget: {', '.join(new)}")
        if fixed:
            print(f"\n{len(fixed)} budgeted stub(s) no longer silent: {', '.join(fixed)}")

    return 1 if new or fixed else 0


if __name__ == "__main__":
    sys.exit(main())

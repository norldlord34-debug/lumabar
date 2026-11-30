#!/usr/bin/env python3
"""Normalize the measured widgets CSV without changing the evidence.

- keeps the raw command list in `commands_raw`,
- drops popover shell noise (`popover_scale`, `popover_fit`, `plugin:*`),
- derives `state` from the captured text: blank / empty / skeleton / data.

The raw text, sizes, files and hashes are untouched.
"""
from __future__ import annotations

import csv
import json
import re
from collections import Counter
from pathlib import Path

ROOT = Path(r"E:/PROYECTS/lumabar")
CSV_PATH = ROOT / "lumabar-clone" / "docs" / "forense" / "widgets-1.2.30.csv"
NOISE = {"popover_scale", "popover_fit", "popover_show", "selfcheck_report", "popover_hide"}
SETUP = re.compile(
    r"(?i)(\bset up\b|\bconnect\b|\bnot signed in\b|\bnot connected\b|"
    r"\bsign in with\b|\bno\b.{0,40}\byet\b|\bnothing\b|\badd\b.{0,30}\bkey\b|"
    r"\bcreate one in\b|\bconfigure\b|\bunavailable\b)"
)


def classify(text: str, raw: str) -> tuple[str, str]:
    text = (text or "").strip()
    if not text:
        return "blank", ""
    if "animate-pulse" in raw:
        return "skeleton", ""
    if SETUP.search(text) and not re.search(r"\d", text):
        return "empty", text[:160]
    return "data", ""


def main():
    rows = list(csv.DictReader(CSV_PATH.open(encoding="utf-8")))
    for r in rows:
        raw = [x.strip() for x in r["commands"].split(",") if x.strip()]
        keep = [x for x in raw if x not in NOISE and not x.startswith("plugin:")]
        r["commands_raw"] = ", ".join(raw)
        r["commands"] = ", ".join(keep)
        state, copy = classify(r["text"], r.get("notes", ""))
        r["state_raw"] = r["state"]
        r["state"] = state
        r["empty_copy"] = copy
    cols = list(rows[0].keys())
    with CSV_PATH.open("w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=cols)
        w.writeheader()
        w.writerows(rows)
    states = Counter(r["state"] for r in rows)
    print(json.dumps({"rows": len(rows), "states": states,
                      "empty": [r["id"] for r in rows if r["state"] == "empty"],
                      "blank": [r["id"] for r in rows if r["state"] == "blank"]}, indent=1))


if __name__ == "__main__":
    main()

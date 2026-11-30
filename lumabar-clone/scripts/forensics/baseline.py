#!/usr/bin/env python3
"""Freeze the 1.2.30 evidence baseline, or verify it later.

Writes ``docs/forense/1.2.30/baseline.json`` with the size and SHA-256 of every
artefact the plan depends on: the official executable, the official MSI, the
frontend recovered from that executable, the pristine bundle and CSS, and the
patched clone tree. Absolute paths stay out of the file; each entry is recorded
relative to ``E:/PROYECTS/lumabar`` so the JSON can move with the project.

``--verify`` re-hashes everything and exits 1 on a mismatch or a missing file,
so the baseline is a gate and not a note.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import platform
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]

ARTIFACTS: list[tuple[str, str, str]] = [
    ("official_exe", "evidencia-1.2.30/lumabar-oficial-1.2.30.exe.bak", "unsigned 1.2.30 executable kept from the installer"),
    ("official_msi", "lumabar-1.2.30-64-bit.msi", "official 1.2.30 installer"),
    ("msi_1_2_29", "lumabar-1.2.29-64-bit.msi", "previous installer, kept for the diff"),
    ("original_js", "frontend-1.2.30/original/assets/index-DTrS_vj5.js", "pristine main bundle extracted from the official exe"),
    ("original_css", "frontend-1.2.30/original/assets/index-apBYfrzm.css", "pristine stylesheet"),
    ("patched_js", "lumabar-clone/dist/assets/index-DTrS_vj5-barclick11.js", "bundle the clone actually loads"),
    ("patched_css", "lumabar-clone/dist/assets/index-apBYfrzm.css", "stylesheet the clone actually loads"),
    ("bundle_1_2_29", "lumabar-clone/dist-1.2.29-backup/assets/index-Cq3B5g79.js", "1.2.29 bundle backup"),
    ("recovery_manifest", "frontend-1.2.30/recovery-manifest.json", "offsets and hashes of every asset recovered from the exe"),
]

DOC = Path(__file__).resolve().parents[2] / "docs" / "forense" / "1.2.30" / "baseline.json"


def digest(path: Path) -> tuple[int, str]:
    sha = hashlib.sha256()
    total = 0
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            sha.update(chunk)
            total += len(chunk)
    return total, sha.hexdigest()


def collect() -> dict[str, object]:
    entries = []
    for label, relative, role in ARTIFACTS:
        path = ROOT / relative
        if path.exists():
            size, sha = digest(path)
            entries.append({"label": label, "path": relative, "role": role, "bytes": size, "sha256": sha, "available": True})
        else:
            entries.append({"label": label, "path": relative, "role": role, "bytes": None, "sha256": None, "available": False})
    return {
        "generated_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "platform": platform.platform(),
        "product_code": "{1E0F9822-679E-4764-8B09-8C6886E44E05}",
        "frontend_version": "1.2.30",
        "method": "SHA-256 of the artefacts as stored in the workspace; no binary is executed",
        "verify": "python scripts/forensics/baseline.py --verify",
        "artifacts": entries,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--json", action="store_true", help="print the baseline instead of writing it")
    parser.add_argument("--verify", action="store_true", help="re-hash and compare against the saved baseline")
    args = parser.parse_args()

    if args.json:
        print(json.dumps(collect(), indent=2))
        return 0

    if args.verify:
        if not DOC.exists():
            print(f"no baseline at {DOC}: run without --verify first")
            return 1
        saved = json.loads(DOC.read_text(encoding="utf-8"))
        problems = 0
        for entry in saved["artifacts"]:
            path = ROOT / entry["path"]
            if not path.exists():
                print(f"MISSING  {entry['label']}  {entry['path']}")
                problems += 1
                continue
            size, sha = digest(path)
            if size != entry["bytes"] or sha != entry["sha256"]:
                print(f"DRIFT    {entry['label']}  {str(entry['sha256'])[:12]} -> {sha[:12]}  ({entry['bytes']} -> {size} B)")
                problems += 1
            else:
                print(f"ok       {entry['label']}  {sha[:12]}  {size} B")
        print(f"verified {'failed' if problems else 'ok'}: {problems} problem(s)")
        return 1 if problems else 0

    baseline = collect()
    DOC.parent.mkdir(parents=True, exist_ok=True)
    DOC.write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8")
    missing = [entry["label"] for entry in baseline["artifacts"] if not entry["available"]]
    print(f"wrote {DOC.relative_to(Path(__file__).resolve().parents[2])} ({len(baseline['artifacts'])} artefacts)")
    if missing:
        print("unavailable: " + ", ".join(missing))
    return 0


if __name__ == "__main__":
    sys.exit(main())

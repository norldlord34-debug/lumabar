#!/usr/bin/env python3
"""Compare dist/ with the recovered 1.2.30 frontend, file by file.

Answers one question: does the shipped frontend weigh the same as the original
bundle, and if not, exactly which bytes account for the difference?

Exits 0 when the two trees are byte-identical (same files, sizes and SHA-256).
"""

from __future__ import annotations

import argparse
import hashlib
import sys
from pathlib import Path

DEFAULT_ORIGINAL = Path("E:/PROYECTS/lumabar/frontend-1.2.30/original")


def manifest(root: Path) -> dict[str, tuple[int, str]]:
    out: dict[str, tuple[int, str]] = {}
    for path in sorted(root.rglob("*")):
        if path.is_file():
            rel = path.relative_to(root).as_posix()
            out[rel] = (path.stat().st_size, hashlib.sha256(path.read_bytes()).hexdigest())
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--original", type=Path, default=DEFAULT_ORIGINAL)
    parser.add_argument("--dist", type=Path, default=Path(__file__).resolve().parents[2] / "dist")
    args = parser.parse_args()

    original, dist = manifest(args.original), manifest(args.dist)
    original_total = sum(size for size, _ in original.values())
    dist_total = sum(size for size, _ in dist.values())

    print(f"original: {args.original}  ({len(original)} files, {original_total} B)")
    print(f"clon:     {args.dist}  ({len(dist)} files, {dist_total} B)")
    print(f"delta:    {dist_total - original_total:+d} B")

    for rel in sorted(set(original) - set(dist)):
        print(f"  missing: {rel}")
    for rel in sorted(set(dist) - set(original)):
        print(f"  extra:   {rel}  ({dist[rel][0]} B)")

    for rel in sorted(set(original) & set(dist)):
        o_size, o_hash = original[rel]
        d_size, d_hash = dist[rel]
        if o_size != d_size:
            print(f"  size:    {rel}  {o_size} -> {d_size}  ({d_size - o_size:+d} B)")
        if o_hash != d_hash:
            print(f"  hash:    {rel}  {o_hash[:12]} -> {d_hash[:12]}")

    identical = original == dist
    print("identical: yes" if identical else "identical: no")
    return 0 if identical else 1


if __name__ == "__main__":
    sys.exit(main())

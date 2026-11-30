#!/usr/bin/env python3
"""Audit the 42 official LumaBar MSI installers without installing or running them.

Pipeline per installer (read-only; no binary is executed, registered or patched):

1. SHA-256 and size of the `.msi`.
2. `Property` table (`ProductVersion`, `ProductCode`, `UpgradeCode`) through
   ``msi.dll`` opened with ``MSIDBOPEN_READONLY``.
3. Payload extraction with 7-Zip: the MSI is an OLE compound file whose
   ``app.cab`` carries ``Path`` (the executable) plus one icon stream.
4. SHA-256 of the executable and recovery of its embedded Tauri assets
   (Brotli-compressed, read from the asset map in ``.rdata``; only the text
   assets are decompressed, the rest is counted by compressed size).
5. Command surface: distinct command names reaching the IPC wrapper of the
   main JS bundle.
6. Static marker scan for the capabilities the clone refuses to reproduce.

Rows land in ``docs/forense/msi_matrix.csv``. ``--verify`` re-hashes the
installers and exits 1 when a recorded hash no longer matches.

Nothing in this script installs, launches or modifies an original artefact.
"""

from __future__ import annotations

import argparse
import csv
import ctypes
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

import brotli
import pefile

DEFAULT_MSI_DIR = Path(r"E:\PROYECTS\lumabar\lumabar original msi")
DEFAULT_SEVEN_ZIP = Path(r"C:\Program Files\7-Zip\7z.exe")
DEFAULT_OUT = Path(__file__).resolve().parents[2] / "docs" / "forense" / "msi_matrix.csv"

# Literal byte patterns searched in the executable. Each entry is
# (column, marker, note). Presence proves the capability is still wired into
# that build; it does not prove which flow reaches it.
MARKERS: list[tuple[str, str, str]] = [
    ("state_vscdb", "state.vscdb", "VS Code / Cursor state database"),
    ("cursor_token", "WorkosCursorSessionToken", "Cursor session token"),
    ("os_crypt", "os_crypt", "Chromium encrypted blob"),
    ("crypt_unprotect", "CryptUnprotectData", "DPAPI unwrap"),
    ("set_windows_hook", "SetWindowsHookEx", "global hook registration"),
    ("wh_keyboard_ll", "WH_KEYBOARD_LL", "literal low-level keyboard hook"),
    ("claude_ua", "claude-code/2.0.0", "spoofed user agent"),
    ("anthropic_api", "api.anthropic.com", "spoof target"),
    ("license_host", "license.lumabar.xyz", "licence / telemetry host"),
    ("ask_host", "ask.lumabar.xyz", "author query service"),
    ("web3forms", "api.web3forms.com", "feedback relay"),
    ("vercel_blob", "blob.vercel-storage.com", "feedback upload"),
]

CALL_BACKTICK = re.compile(r"I\(`([A-Za-z0-9_]+)`")
CALL_PLAIN = re.compile(r'\bI\("([A-Za-z0-9_]+)"')
CALL_TEMPLATE = re.compile(r"\b([A-Za-z_$][\w$]*)\(`([a-z][a-z0-9_]*)`")
# Identifiers that take backtick strings but are not the IPC wrapper.
NOT_INVOKE = {
    "addEventListener", "removeEventListener", "dispatchEvent", "querySelector", "querySelectorAll",
    "getElementById", "setAttribute", "removeAttribute", "getAttribute", "createElement", "appendChild",
    "insertBefore", "removeChild", "setTimeout", "setInterval", "requestAnimationFrame", "matchMedia",
    "then", "catch", "finally", "map", "filter", "forEach", "some", "every", "reduce", "observe",
}
DIRECT_WRAPPER = re.compile(
    r"(?:function\s+(\w+)\s*\([^)]{0,60}\)\s*\{\s*return\s+window\.__TAURI_INTERNALS__\.invoke\("
    r"|(\w+)\s*=\s*\([^)]{0,60}\)\s*=>\s*window\.__TAURI_INTERNALS__\.invoke\()"
)
TEXT_ASSET = (".js", ".css", ".html", ".json", ".svg", ".txt")
HOST = re.compile(r"https://[a-z0-9][a-z0-9.-]*\.[a-z]{2,}")
VERSION_RE = re.compile(r"(\d+)\.(\d+)\.(\d+)")
ASSET_KEY = re.compile(r"^/?[A-Za-z0-9_./@+ -]+\.[A-Za-z0-9]+$")


def log(message: str) -> None:
    print(message, flush=True)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_path(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def version_key(path: Path) -> tuple[int, int, int]:
    match = VERSION_RE.search(path.name)
    if not match:
        return (0, 0, 0)
    return tuple(int(part) for part in match.groups())  # type: ignore[return-value]


def msi_properties(path: Path) -> dict[str, str]:
    """Read the ``Property`` table without installing anything."""
    if os.name != "nt":
        return {}
    try:
        msi = ctypes.WinDLL("msi.dll")
    except OSError:
        return {}
    msi.MsiOpenDatabaseW.argtypes = [ctypes.c_wchar_p, ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
    msi.MsiOpenDatabaseW.restype = ctypes.c_uint
    msi.MsiDatabaseOpenViewW.argtypes = [ctypes.c_void_p, ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_void_p)]
    msi.MsiDatabaseOpenViewW.restype = ctypes.c_uint
    msi.MsiViewExecute.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    msi.MsiViewExecute.restype = ctypes.c_uint
    msi.MsiViewFetch.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
    msi.MsiViewFetch.restype = ctypes.c_uint
    msi.MsiRecordGetStringW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_ulong)]
    msi.MsiRecordGetStringW.restype = ctypes.c_uint
    msi.MsiCloseHandle.argtypes = [ctypes.c_void_p]
    msi.MsiCloseHandle.restype = ctypes.c_uint

    database = ctypes.c_void_p()
    # MSIDBOPEN_READONLY == 0 as the persist argument.
    if msi.MsiOpenDatabaseW(str(path), None, ctypes.byref(database)) != 0:
        return {}

    properties: dict[str, str] = {}
    view = ctypes.c_void_p()
    try:
        if msi.MsiDatabaseOpenViewW(database, "SELECT `Property`,`Value` FROM `Property`", ctypes.byref(view)) != 0:
            return properties
        if msi.MsiViewExecute(view, None) != 0:
            return properties
        record = ctypes.c_void_p()
        buffer = ctypes.create_unicode_buffer(2048)
        while msi.MsiViewFetch(view, ctypes.byref(record)) == 0:
            try:
                fields: list[str] = []
                for field in (1, 2):
                    size = ctypes.c_ulong(len(buffer))
                    if msi.MsiRecordGetStringW(record, field, buffer, ctypes.byref(size)) == 0:
                        fields.append(buffer.value)
                    else:
                        fields.append("")
                if len(fields) == 2 and fields[0]:
                    properties[fields[0]] = fields[1]
            finally:
                msi.MsiCloseHandle(record)
    finally:
        if view:
            msi.MsiCloseHandle(view)
        msi.MsiCloseHandle(database)
    return properties


def extract_payload(msi: Path, seven_zip: Path, destination: Path) -> tuple[Path | None, str]:
    """Decompress the MSI payload with 7-Zip and return ``(exe, error)``."""
    if not seven_zip.exists():
        return None, f"seven_zip_missing:{seven_zip}"
    completed = subprocess.run(
        [str(seven_zip), "x", "-y", f"-o{destination}", str(msi)],
        capture_output=True,
        text=True,
    )
    candidates = [path for path in destination.rglob("*") if path.is_file() and path.stat().st_size > 1 << 20]
    if not candidates:
        detail = " ".join(completed.stderr.split())[:180]
        return None, f"7z_exit={completed.returncode}:{detail}" if detail else f"7z_exit={completed.returncode}"
    return max(candidates, key=lambda path: path.stat().st_size), ""


def _section_span(pe: pefile.PE, va: int) -> int | None:
    base = pe.OPTIONAL_HEADER.ImageBase
    rva = va - base
    for section in pe.sections:
        if section.VirtualAddress <= rva < section.VirtualAddress + section.SizeOfRawData:
            return section.PointerToRawData + rva - section.VirtualAddress
    return None


def tauri_assets(data: bytes) -> tuple[dict[str, bytes], int, int]:
    """Recover the webview assets from the executable.

    Returns ``(text_assets, asset_count, compressed_bytes)``. Only text assets
    are decompressed: Brotli over every font and PNG would triple the runtime
    and adds nothing to the audit.
    """
    pe = pefile.PE(data=data, fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    image_end = base + pe.OPTIONAL_HEADER.SizeOfImage
    assets: dict[str, bytes] = {}
    count = 0
    compressed = 0
    for section in pe.sections:
        if section.Name.rstrip(b"\0") not in (b".rdata", b".data"):
            continue
        start = section.PointerToRawData
        end = start + section.SizeOfRawData
        for at in range(start, max(start, end - 32), 8):
            keyptr, keylen, valptr, vallen = struct.unpack_from("<QQQQ", data, at)
            if not (2 <= keylen <= 300 and 1 <= vallen <= 40_000_000):
                continue
            if not (base <= keyptr < image_end and base <= valptr < image_end):
                continue
            try:
                key_offset = _section_span(pe, keyptr)
                value_offset = _section_span(pe, valptr)
                if key_offset is None or value_offset is None:
                    continue
                key = data[key_offset : key_offset + keylen].decode("utf-8")
                if not ASSET_KEY.match(key):
                    continue
                if value_offset + vallen > len(data):
                    continue
                key = "/" + key.lstrip("/")
                if not key.lower().endswith(TEXT_ASSET):
                    if key not in assets:
                        count += 1
                        compressed += vallen
                        assets[key] = b""
                    continue
                content = brotli.decompress(data[value_offset : value_offset + vallen])
            except (UnicodeDecodeError, brotli.error, struct.error):
                continue
            if key not in assets:
                count += 1
                compressed += vallen
            assets[key] = content
    return {key: content for key, content in assets.items() if content}, count, compressed


def command_surface(text: str) -> tuple[int, str]:
    """Count distinct command names and say which detector produced the count.

    Two shapes exist across the suite: 1.2.x calls the minified wrapper as
    ``I(`name`, payload)``, while earlier Tauri v1 bundles go through the
    function that returns ``window.__TAURI_INTERNALS__.invoke``, whose name the
    minifier changes per build. The larger count wins, so a build is never
    credited with fewer commands just because its wrapper was named differently.
    """
    backtick = set(CALL_BACKTICK.findall(text)) | set(CALL_PLAIN.findall(text))
    # The wrapper is minified per build (`C`, `L`, `I`...), so it is identified by
    # shape: the identifier that receives the most distinct backticked names.
    buckets: dict[str, set[str]] = {}
    for name, command in CALL_TEMPLATE.findall(text):
        if name in NOT_INVOKE:
            continue
        buckets.setdefault(name, set()).add(command)
    best_name, best_set = ("", set())
    if buckets:
        best_name, best_set = max(buckets.items(), key=lambda item: len(item[1]))
    if len(best_set) >= 20:
        return len(best_set), f"wrapper:{best_name}"
    wrapper = None
    for match in DIRECT_WRAPPER.finditer(text):
        wrapper = match.group(1) or match.group(2)
        break
    direct: set[str] = set()
    if wrapper:
        direct = set(re.findall(r"\b" + re.escape(wrapper) + r"\(`([A-Za-z0-9_:|-]+)`", text))
    if len(direct) > len(backtick):
        return len(direct), f"wrapper:{wrapper}"
    return len(backtick), "I()" if backtick else "none"


def main_bundle(assets: dict[str, bytes]) -> tuple[str, bytes] | tuple[None, None]:
    candidates = [
        (name, content)
        for name, content in assets.items()
        if name.endswith(".js") and "index-" in name
    ]
    if not candidates:
        candidates = [(name, content) for name, content in assets.items() if name.endswith(".js")]
    if not candidates:
        return None, None
    return max(candidates, key=lambda item: len(item[1]))


def scan_markers(data: bytes) -> dict[str, bool]:
    found: dict[str, bool] = {}
    for column, marker, _ in MARKERS:
        needle = marker.encode("ascii")
        wide = marker.encode("utf-16-le")
        found[column] = needle in data or wide in data
    return found


def file_version(pe_path: Path) -> str:
    try:
        pe = pefile.PE(str(pe_path), fast_load=False)
    except pefile.PEFormatError:
        return ""
    for entry in getattr(pe, "FileInfo", []) or []:
        for item in entry:
            if not isinstance(item, list):
                continue
            for value in item:
                if getattr(value, "Key", b"") == b"FileVersion":
                    try:
                        return str(value.String, "utf-8", "replace").strip()
                    except Exception:  # noqa: BLE001 - defensive: any weird encoding
                        return ""
    return ""


def audit(msi: Path, seven_zip: Path, keep: bool, work_dir: Path | None = None) -> dict[str, object]:
    row: dict[str, object] = {"version": ".".join(map(str, version_key(msi))), "msi": msi.name}
    row["msi_bytes"] = msi.stat().st_size
    row["msi_sha256"] = sha256_path(msi)
    properties = msi_properties(msi)
    row["product_version"] = properties.get("ProductVersion", "")
    row["product_code"] = properties.get("ProductCode", "")
    row["upgrade_code"] = properties.get("UpgradeCode", "")
    row["exe_bytes"] = None
    row["exe_sha256"] = ""
    row["exe_version"] = ""
    row["assets"] = None
    row["assets_compressed_bytes"] = None
    row["js"] = ""
    row["js_bytes"] = None
    row["js_sha256"] = ""
    row["commands"] = None
    row["commands_method"] = ""
    row["js_markers"] = ""
    row["js_hosts"] = ""
    notes: list[str] = []
    for column, _, _ in MARKERS:
        row[column] = None

    workdir = Path(tempfile.mkdtemp(prefix="lumabar-msi-", dir=work_dir))
    try:
        payload, error = extract_payload(msi, seven_zip, workdir)
        if payload is None:
            notes.append("payload_not_extracted")
            if error:
                notes.append(error)
        else:
            data = payload.read_bytes()
            row["exe_bytes"] = len(data)
            row["exe_sha256"] = sha256_bytes(data)
            row["exe_version"] = file_version(payload)
            for column, present in scan_markers(data).items():
                row[column] = 1 if present else 0
            assets, asset_count, asset_bytes = tauri_assets(data)
            row["assets"] = asset_count
            row["assets_compressed_bytes"] = asset_bytes
            name, content = main_bundle(assets)
            if content is None:
                notes.append("bundle_not_recovered")
            else:
                text = content.decode("utf-8", "replace")
                commands, method = command_surface(text)
                row["js"] = Path(name).name
                row["js_bytes"] = len(content)
                row["js_sha256"] = sha256_bytes(content)
                row["commands"] = commands
                row["commands_method"] = method
                js_bytes = content
                in_bundle = scan_markers(js_bytes)
                row["js_markers"] = " ".join(column for column, present in in_bundle.items() if present)
                row["js_hosts"] = ";".join(sorted(set(HOST.findall(text))))
                if commands == 0:
                    notes.append("commands_not_detected")
            if not asset_count:
                notes.append("asset_map_not_found")
    finally:
        if keep:
            log(f"  extracted kept at {workdir}")
        else:
            shutil.rmtree(workdir, ignore_errors=True)
    row["notes"] = ";".join(notes)
    return row


def write_csv(rows: list[dict[str, object]], out: Path) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    columns = list(rows[0].keys())
    with out.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=columns)
        writer.writeheader()
        writer.writerows(rows)


def verify(msi_dir: Path, out: Path) -> int:
    if not out.exists():
        log(f"no matrix at {out}: run without --verify first")
        return 1
    problems = 0
    with out.open(encoding="utf-8", newline="") as handle:
        for row in csv.DictReader(handle):
            path = msi_dir / row["msi"]
            if not path.exists():
                log(f"MISSING  {row['msi']}")
                problems += 1
                continue
            actual = sha256_path(path)
            if actual != row["msi_sha256"]:
                log(f"DRIFT    {row['msi']} {row['msi_sha256'][:12]} -> {actual[:12]}")
                problems += 1
    log(f"verified {'failed' if problems else 'ok'}: {problems} problem(s)")
    return 1 if problems else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--msi-dir", type=Path, default=DEFAULT_MSI_DIR)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--seven-zip", type=Path, default=DEFAULT_SEVEN_ZIP)
    parser.add_argument("--limit", type=int, default=0, help="audit only the first N installers (ascending version)")
    parser.add_argument("--verify", action="store_true", help="re-hash the installers against the saved matrix")
    parser.add_argument("--work-dir", type=Path, default=None, help="scratch directory (each payload is ~46 MB, removed afterwards)")
    parser.add_argument("--keep-extracted", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    if args.verify:
        return verify(args.msi_dir, args.out)
    if not args.msi_dir.is_dir():
        log(f"no MSI directory at {args.msi_dir}")
        return 1
    installers = sorted(args.msi_dir.glob("*.msi"), key=version_key)
    if args.limit:
        installers = installers[: args.limit]
    if not installers:
        log(f"no .msi under {args.msi_dir}")
        return 1

    rows: list[dict[str, object]] = []
    for index, msi in enumerate(installers, 1):
        log(f"[{index}/{len(installers)}] {msi.name}")
        rows.append(audit(msi, args.seven_zip, args.keep_extracted, args.work_dir))
    write_csv(rows, args.out)

    in_place = args.out.is_relative_to(Path(__file__).resolve().parents[2])
    shown = args.out.relative_to(Path(__file__).resolve().parents[2]) if in_place else args.out
    log(f"wrote {len(rows)} rows to {shown}")

    summary = {
        "installed_msi": len(rows),
        "distinct_msi_hashes": len({row["msi_sha256"] for row in rows}),
        "with_payload": sum(1 for row in rows if row["exe_sha256"]),
        "with_bundle": sum(1 for row in rows if row["js_sha256"]),
        "first_with_bundle": next((row["version"] for row in rows if row["js_sha256"]), None),
        "first_markers": {
            column: next(
                (
                    row["version"]
                    for row in rows
                    if row[column] == 1 or column in str(row.get("js_markers", "")).split()
                ),
                None,
            )
            for column, _, _ in MARKERS
        },
        "generated": datetime.now(timezone.utc).isoformat(timespec="seconds"),
    }
    if args.json:
        print(json.dumps(summary, indent=2))
    else:
        log(
            f"{summary['installed_msi']} installers, {summary['distinct_msi_hashes']} distinct hashes, "
            f"{summary['with_payload']} payloads, {summary['with_bundle']} bundles"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())

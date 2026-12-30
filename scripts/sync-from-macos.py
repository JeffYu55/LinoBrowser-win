#!/usr/bin/env python3
"""Sync reusable platform-independent assets from the macOS LinoBrowser repo.

Copies WebScripts (agent-runtime.js, mark.js), AdBlock filter baselines,
emoji dataset, brand icons (building a multi-size Windows .ico), capsule logos,
and converts Localizable.xcstrings into en.json / zh-Hans.json.
"""

from __future__ import annotations

import argparse
import json
import shutil
import struct
import sys
from pathlib import Path


def build_ico_from_pngs(png_paths: list[Path], out_ico: Path) -> None:
    """Pack multiple PNG icons into a Windows Vista+ PNG-in-ICO container."""
    entries: list[tuple[int, int, bytes]] = []
    for p in png_paths:
        if not p.is_file():
            continue
        data = p.read_bytes()
        if data[:8] != b"\x89PNG\r\n\x1a\n":
            raise ValueError(f"Not a valid PNG: {p}")
        width, height = struct.unpack(">II", data[16:24])
        if width > 256 or height > 256:
            continue
        entries.append((width, height, data))

    if not entries:
        raise RuntimeError("No valid <=256px PNG files found to build lino.ico")

    entries.sort(key=lambda item: item[0])
    header = struct.pack("<HHH", 0, 1, len(entries))
    offset = 6 + 16 * len(entries)
    dir_entries = bytearray()
    payload = bytearray()

    for width, height, data in entries:
        w_byte = 0 if width == 256 else width
        h_byte = 0 if height == 256 else height
        dir_entries.extend(
            struct.pack("<BBBBHHII", w_byte, h_byte, 0, 0, 1, 32, len(data), offset)
        )
        payload.extend(data)
        offset += len(data)

    out_ico.parent.mkdir(parents=True, exist_ok=True)
    out_ico.write_bytes(bytes(header) + bytes(dir_entries) + bytes(payload))


def export_xcstrings(xcstrings_path: Path, out_dir: Path) -> dict[str, int]:
    """Convert Apple .xcstrings catalog into flat per-locale JSON dictionaries."""
    raw = json.loads(xcstrings_path.read_text(encoding="utf-8"))
    strings = raw.get("strings", {})
    locales: dict[str, dict[str, str]] = {"en": {}, "zh-Hans": {}}

    for key, entry in strings.items():
        locs = entry.get("localizations", {})
        en_val = (
            locs.get("en", {}).get("stringUnit", {}).get("value")
            if isinstance(locs.get("en"), dict)
            else None
        )
        zh_val = (
            locs.get("zh-Hans", {}).get("stringUnit", {}).get("value")
            if isinstance(locs.get("zh-Hans"), dict)
            else None
        )
        locales["en"][key] = en_val if en_val is not None else key
        locales["zh-Hans"][key] = zh_val if zh_val is not None else locales["en"][key]

    out_dir.mkdir(parents=True, exist_ok=True)
    counts: dict[str, int] = {}
    for locale, mapping in locales.items():
        target = out_dir / f"{locale}.json"
        target.write_text(
            json.dumps(mapping, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        counts[locale] = len(mapping)
    return counts


def copy_file(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)


def main() -> int:
    parser = argparse.ArgumentParser(description="Sync assets from LinoBrowser macOS repo")
    parser.add_argument(
        "--src",
        type=Path,
        default=Path(__file__).resolve().parents[2],
        help="Path to LinoBrowser macOS repository root",
    )
    parser.add_argument(
        "--dst",
        type=Path,
        default=Path(__file__).resolve().parents[1],
        help="Path to lino-browser-win repository root",
    )
    args = parser.parse_args()

    src: Path = args.src.resolve()
    dst: Path = args.dst.resolve()

    # 1. License & third-party notices
    for doc in ("LICENSE", "THIRD_PARTY_NOTICES.md"):
        if (src / doc).is_file():
            copy_file(src / doc, dst / doc)

    # 2. Pure standard JS WebScripts (zero WebKit coupling)
    for js_name in ("agent-runtime.js", "mark.js", "duckduckgo-autofill.js"):
        src_js = src / "lino/Resources/WebScripts" / js_name
        if not src_js.is_file():
            raise FileNotFoundError(f"Missing required script: {src_js}")
        copy_file(src_js, dst / "resources/webscripts" / js_name)

    # 2b. Cross-platform Rust Passkey caBLE v2 hybrid transport crate (btleplug supports WinRT BLE)
    cable_src = src / "rust/lino-cable"
    cable_dst = dst / "crates/lino-cable"
    if cable_src.is_dir():
        for rel in ("Cargo.toml", "src/lib.rs", "src/cable.rs"):
            if (cable_src / rel).is_file():
                copy_file(cable_src / rel, cable_dst / rel)
    cable_hdr = src / "lino/Resources/lib/lino_cable.h"
    if cable_hdr.is_file():
        copy_file(cable_hdr, dst / "src/host/bridge/lino_cable.h")

    # 3. AdBlock baseline lists + scriptlets + extended CSS
    adblock_src = src / "lino/Resources/AdBlock"
    adblock_dst = dst / "resources/adblock"
    adblock_dst.mkdir(parents=True, exist_ok=True)
    adblock_count = 0
    for f in sorted(adblock_src.iterdir()):
        if f.is_file():
            copy_file(f, adblock_dst / f.name)
            adblock_count += 1

    # 4. Emoji dataset
    emoji_src = src / "lino/Shared/EmojiPicker/emoji-set.json"
    if emoji_src.is_file():
        copy_file(emoji_src, dst / "resources/assets/emoji-set.json")

    # 5. App icons & Windows multi-size .ico
    iconset = src / "lino/Assets/Catalogs/Assets.xcassets/LinoIcon.appiconset"
    png_sizes = [
        iconset / f"Icon-{size}.png" for size in (16, 32, 64, 128, 256)
    ]
    build_ico_from_pngs(png_sizes, dst / "resources/assets/lino.ico")
    for brand in ("icon.png", "lino-app-icon-1024.png", "the-lino-logo.png", "the-lino-arrow.svg"):
        if (src / "assets" / brand).is_file():
            copy_file(src / "assets" / brand, dst / "resources/assets" / brand)

    # 6. Search engine capsule icons
    capsule_root = src / "lino/Assets/Catalogs/Capsule.xcassets"
    capsule_count = 0
    if capsule_root.is_dir():
        for img in sorted(capsule_root.rglob("*")):
            if img.is_file() and img.suffix.lower() in {".svg", ".png"}:
                copy_file(img, dst / "resources/assets/capsules" / img.name)
                capsule_count += 1

    # 7. Localization (.xcstrings -> JSON)
    xcstrings = src / "lino/Resources/Localizable.xcstrings"
    i18n_counts = export_xcstrings(xcstrings, dst / "resources/i18n")

    print(
        f"Sync complete:\n"
        f"  - WebScripts: agent-runtime.js, mark.js\n"
        f"  - AdBlock files: {adblock_count}\n"
        f"  - Capsule icons: {capsule_count}\n"
        f"  - Windows icon: resources/assets/lino.ico\n"
        f"  - i18n strings: {i18n_counts}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Resolves the latest upstream stable CEF / Chromium build from SpotifyCDN index.json.

Usage:
  python3 scripts/cef/resolve_latest_cef.py --self-test
  python3 scripts/cef/resolve_latest_cef.py --channel stable --platform windows64 --write
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

SPOTIFY_INDEX_URL = "https://cef-builds.spotifycdn.com/index.json"
AUTOMATE_URL = "https://raw.githubusercontent.com/chromiumembedded/cef/master/tools/automate/automate-git.py"
CHROMIUM_VER_RE = re.compile(r"chromium-(\d+)\.(\d+)\.(\d+)\.(\d+)")


def parse_latest_from_index(
    index_data: dict[str, Any],
    platform: str = "windows64",
    channel: str = "stable",
) -> dict[str, str]:
    plat_block = index_data.get(platform)
    if not isinstance(plat_block, dict):
        raise ValueError(f"Platform '{platform}' not found in CEF index.json")

    versions = plat_block.get("versions", [])
    candidates: list[tuple[tuple[int, int, int, int], dict[str, str]]] = []
    for entry in versions:
        if channel and entry.get("channel") != channel:
            continue
        cef_ver = str(entry.get("cef_version", ""))
        chrom_ver = str(entry.get("chromium_version", ""))
        if not chrom_ver:
            m = CHROMIUM_VER_RE.search(cef_ver)
            if m:
                chrom_ver = f"{m.group(1)}.{m.group(2)}.{m.group(3)}.{m.group(4)}"
        parts = chrom_ver.split(".")
        if len(parts) != 4 or not all(p.isdigit() for p in parts):
            continue
        ver_tuple = (int(parts[0]), int(parts[1]), int(parts[2]), int(parts[3]))
        branch = parts[2]
        minimal_file = ""
        for f in entry.get("files", []):
            if f.get("type") == "minimal":
                minimal_file = str(f.get("name", ""))
                break
        minimal_url = (
            f"https://cef-builds.spotifycdn.com/{urllib.parse.quote(minimal_file)}"
            if minimal_file
            else ""
        )
        candidates.append((
            ver_tuple,
            {
                "cef_branch": branch,
                "chromium_major": parts[0],
                "chromium_version": chrom_ver,
                "cef_version": cef_ver,
                "cef_artifact_tag": f"cef-kernel-{chrom_ver}",
                "minimal_archive": minimal_file,
                "minimal_download_url": minimal_url,
                "channel": str(entry.get("channel", channel)),
            },
        ))

    if not candidates:
        raise RuntimeError(f"No matching CEF builds found for platform={platform}, channel={channel}")

    candidates.sort(key=lambda item: item[0], reverse=True)
    return candidates[0][1]


def write_version_files(repo_root: Path, resolved: dict[str, str]) -> None:
    ver_file = repo_root / "patches/CHROMIUM_VERSION"
    ver_file.write_text(
        f"CEF_BRANCH={resolved['cef_branch']}\n"
        f"CHROMIUM_MAJOR={resolved['chromium_major']}\n"
        f"CHROMIUM_VERSION={resolved['chromium_version']}\n"
        f"CEF_ARTIFACT_TAG={resolved['cef_artifact_tag']}\n"
        f"CEF_REPO_URL=https://github.com/chromiumembedded/cef\n"
        f"CEF_AUTOMATE_URL={AUTOMATE_URL}\n",
        encoding="utf-8",
    )

    hooks_path = repo_root / "patches/chromium/HOOKS.json"
    if hooks_path.is_file():
        hooks = json.loads(hooks_path.read_text(encoding="utf-8"))
        hooks["chromiumVersion"] = resolved["chromium_version"]
        hooks["cefBranch"] = resolved["cef_branch"]
        hooks_path.write_text(json.dumps(hooks, indent=2) + "\n", encoding="utf-8")


def run_self_test() -> int:
    sample_index = {
        "windows64": {
            "versions": [
                {
                    "channel": "stable",
                    "cef_version": "158.0.7+g8900448+chromium-158.0.8127.108",
                    "chromium_version": "158.0.8127.108",
                    "files": [{"type": "minimal", "name": "cef_binary_158.0.7_windows64_minimal.tar.bz2"}],
                },
                {
                    "channel": "stable",
                    "cef_version": "159.0.4+g1a2b3c4+chromium-159.0.8154.113",
                    "chromium_version": "159.0.8154.113",
                    "files": [{"type": "minimal", "name": "cef_binary_159.0.4_windows64_minimal.tar.bz2"}],
                },
                {
                    "channel": "beta",
                    "cef_version": "160.0.1+gdeadbee+chromium-160.0.8190.12",
                    "chromium_version": "160.0.8190.12",
                    "files": [{"type": "minimal", "name": "cef_binary_160.0.1_windows64_minimal.tar.bz2"}],
                },
            ]
        }
    }
    stable = parse_latest_from_index(sample_index, platform="windows64", channel="stable")
    assert stable["chromium_major"] == "159"
    assert stable["cef_branch"] == "8154"
    assert stable["chromium_version"] == "159.0.8154.113"
    assert stable["cef_artifact_tag"] == "cef-kernel-159.0.8154.113"

    beta = parse_latest_from_index(sample_index, platform="windows64", channel="beta")
    assert beta["chromium_major"] == "160" and beta["cef_branch"] == "8190"

    print("resolve_latest_cef.py self-test PASSED (stable=159/8154, beta=160/8190)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Resolve latest upstream CEF/Chromium build")
    parser.add_argument("--platform", default="windows64")
    parser.add_argument("--channel", default="stable", choices=["stable", "beta"])
    parser.add_argument("--write", action="store_true", help="Update patches/CHROMIUM_VERSION and HOOKS.json")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    req = urllib.request.Request(SPOTIFY_INDEX_URL, headers={"User-Agent": "LinoBrowser-CEF-Resolver/1.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        index_data = json.loads(resp.read().decode("utf-8"))

    resolved = parse_latest_from_index(index_data, platform=args.platform, channel=args.channel)
    if args.write:
        repo_root = Path(__file__).resolve().parents[2]
        write_version_files(repo_root, resolved)
    print(json.dumps(resolved, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())

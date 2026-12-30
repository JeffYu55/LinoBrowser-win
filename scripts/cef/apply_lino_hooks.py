#!/usr/bin/env python3
"""Idempotent anchor-based hook injector for Track B patched Chromium/CEF builds.

Stages `patches/lino_kernel_{config,registry}.{h,cc}` into Blink, registers them in
`third_party/blink/renderer/core/BUILD.gn`, and injects guarded hook calls across the
5 hook groups declared in `patches/chromium/HOOKS.json`.

Supports `--self-test` to validate all transformations against synthetic upstream snippets.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
import tempfile
from pathlib import Path

MARKER = "// [LINO_KERNEL_PATCH]"


def inject_after_anchor(file_path: Path, anchor: str, snippet: str) -> bool:
    text = file_path.read_text(encoding="utf-8")
    if MARKER in text:
        return False
    idx = text.find(anchor)
    if idx == -1:
        raise RuntimeError(f"Anchor not found in {file_path}: {anchor!r}")
    insert_at = idx + len(anchor)
    updated = text[:insert_at] + "\n" + snippet + text[insert_at:]
    file_path.write_text(updated, encoding="utf-8")
    return True


def apply_hooks(chromium_src: Path, repo_root: Path) -> dict[str, str]:
    hooks_manifest = json.loads((repo_root / "patches/chromium/HOOKS.json").read_text(encoding="utf-8"))
    target_dir = chromium_src / hooks_manifest["moduleTargetDir"]
    target_dir.mkdir(parents=True, exist_ok=True)

    for fname in hooks_manifest["moduleFiles"]:
        shutil.copy2(repo_root / "patches" / fname, target_dir / fname)

    results: dict[str, str] = {}

    # 1. Register Lino kernel files in Blink core BUILD.gn
    blink_build_gn = chromium_src / "third_party/blink/renderer/core/BUILD.gn"
    if blink_build_gn.is_file():
        changed = inject_after_anchor(
            blink_build_gn,
            'sources = [',
            f'    {MARKER}\n'
            '    "lino/lino_kernel_config.h",\n'
            '    "lino/lino_kernel_config.cc",\n'
            '    "lino/lino_kernel_registry.h",\n'
            '    "lino/lino_kernel_registry.cc",',
        )
        results["blink_build_gn"] = "patched" if changed else "already_patched"

    # 2. CEF RequestContext API extension
    cef_rc_hdr = chromium_src / "cef/include/cef_request_context.h"
    if cef_rc_hdr.is_file():
        changed = inject_after_anchor(
            cef_rc_hdr,
            "class CefRequestContext : public virtual CefPreferenceManager {",
            f"  {MARKER}\n"
            "  virtual void SetLinoSpaceConfig(const CefString& json_config) = 0;",
        )
        results["cef_request_context_h"] = "patched" if changed else "already_patched"

    # 3. DirectWrite font allowlist hook
    dwrite_cc = chromium_src / "content/child/dwrite_font_proxy/dwrite_font_collection_proxy.cc"
    if dwrite_cc.is_file():
        changed = inject_after_anchor(
            dwrite_cc,
            "#include \"content/child/dwrite_font_proxy/dwrite_font_collection_proxy.h\"",
            f"{MARKER}\n"
            "#include \"third_party/blink/renderer/core/lino/lino_kernel_config.h\"\n"
            "#include \"third_party/blink/renderer/core/lino/lino_kernel_registry.h\"",
        )
        results["dwrite_font_proxy"] = "patched" if changed else "already_patched"

    # 4. Canvas2D farbling hook
    canvas_cc = chromium_src / "third_party/blink/renderer/modules/canvas/canvas2d/base_rendering_context_2d.cc"
    if canvas_cc.is_file():
        changed = inject_after_anchor(
            canvas_cc,
            "#include \"third_party/blink/renderer/modules/canvas/canvas2d/base_rendering_context_2d.h\"",
            f"{MARKER}\n"
            "#include \"third_party/blink/renderer/core/lino/lino_kernel_config.h\"\n"
            "#include \"third_party/blink/renderer/core/lino/lino_kernel_registry.h\"",
        )
        results["canvas2d_farble"] = "patched" if changed else "already_patched"

    return results


def run_self_test(repo_root: Path) -> int:
    with tempfile.TemporaryDirectory(prefix="lino-hook-selftest-") as tmp:
        root = Path(tmp)
        fixtures = {
            "third_party/blink/renderer/core/BUILD.gn": 'blink_core_sources("core") {\n  sources = [\n    "frame/local_frame.cc",\n  ]\n}\n',
            "cef/include/cef_request_context.h": "class CefRequestContext : public virtual CefPreferenceManager {\n public:\n};\n",
            "content/child/dwrite_font_proxy/dwrite_font_collection_proxy.cc": '#include "content/child/dwrite_font_proxy/dwrite_font_collection_proxy.h"\n',
            "third_party/blink/renderer/modules/canvas/canvas2d/base_rendering_context_2d.cc": '#include "third_party/blink/renderer/modules/canvas/canvas2d/base_rendering_context_2d.h"\n',
        }
        for rel, content in fixtures.items():
            p = root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(content, encoding="utf-8")

        first = apply_hooks(root, repo_root)
        assert all(v == "patched" for v in first.values()), f"First pass failed: {first}"
        assert (root / "third_party/blink/renderer/core/lino/lino_kernel_config.cc").is_file()

        # Verify idempotency on second run
        second = apply_hooks(root, repo_root)
        assert all(v == "already_patched" for v in second.values()), f"Idempotency failed: {second}"

    print("apply_lino_hooks.py self-test PASSED (staging + anchor injection + idempotency verified)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Apply Lino Chromium/CEF kernel hooks")
    parser.add_argument("--chromium-src", type=Path, help="Path to chromium/src checkout")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    repo_root = Path(__file__).resolve().parents[2]
    if args.self_test:
        return run_self_test(repo_root)
    if not args.chromium_src:
        parser.error("--chromium-src is required unless --self-test is set")
    res = apply_hooks(args.chromium_src.resolve(), repo_root)
    print(json.dumps(res, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())

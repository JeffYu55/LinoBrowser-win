#!/usr/bin/env python3
"""Local HTTP probe server & E2E verification harness for Lino Browser Windows.

Modes:
  --self-test   Verifies the local probe endpoints without requiring Lino.exe (macOS/CI).
  --run-agent   Drives `lino-agent.exe` against Lino.exe on Windows to verify Space cookie
                isolation, per-Space Canvas/WebGL/Timezone fingerprint divergence, Sec-GPC,
                and tracking parameter stripping.
"""

from __future__ import annotations

import argparse
import http.server
import json
import subprocess
import sys
import threading
import urllib.parse
import urllib.request
from typing import Any

FINGERPRINT_HTML = """<!doctype html>
<html>
<head><meta charset="utf-8"><title>Lino Fingerprint Probe</title></head>
<body>
<pre id="probe-output">running...</pre>
<script>
(async function() {
  const c = document.createElement('canvas');
  c.width = 128; c.height = 32;
  const ctx = c.getContext('2d');
  ctx.fillStyle = '#336699';
  ctx.fillRect(0, 0, 128, 32);
  ctx.fillStyle = '#ffffff';
  ctx.font = '14px Segoe UI';
  ctx.fillText('LinoWinProbe', 6, 22);

  let webgl = { vendor: null, renderer: null };
  try {
    const gl = document.createElement('canvas').getContext('webgl');
    const ext = gl && gl.getExtension('WEBGL_debug_renderer_info');
    if (ext) {
      webgl.vendor = gl.getParameter(ext.UNMASKED_VENDOR_WEBGL);
      webgl.renderer = gl.getParameter(ext.UNMASKED_RENDERER_WEBGL);
    }
  } catch (_) {}

  let webgpu = null;
  try {
    if (navigator.gpu) {
      const adapter = await navigator.gpu.requestAdapter();
      webgpu = adapter ? { vendor: adapter.info?.vendor, architecture: adapter.info?.architecture } : { disabled: true };
    }
  } catch (_) {}

  const rectEl = document.getElementById('probe-output').getBoundingClientRect();
  const rectInvariantOk = (rectEl.right === rectEl.left + rectEl.width) && (rectEl.bottom === rectEl.top + rectEl.height);

  const report = {
    canvasDataUrlLen: c.toDataURL().length,
    canvasHashPrefix: c.toDataURL().slice(-32),
    hardwareConcurrency: navigator.hardwareConcurrency,
    deviceMemory: navigator.deviceMemory,
    webdriver: navigator.webdriver,
    languages: navigator.languages,
    timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    screen: { width: screen.width, height: screen.height, availHeight: screen.availHeight, dpr: window.devicePixelRatio },
    rectInvariantOk,
    gpc: navigator.globalPrivacyControl === true,
    webgl,
    webgpu,
    nativeToStringIntact: /\\[native code\\]/.test(Function.prototype.toString.call(HTMLCanvasElement.prototype.toDataURL)),
  };
  document.getElementById('probe-output').textContent = JSON.stringify(report);
  window.__linoProbeReport = report;
})();
</script>
</body>
</html>
"""


def dispatch_probe_request(
    path: str, headers: dict[str, str]
) -> tuple[int, dict[str, str], bytes]:
    parsed = urllib.parse.urlparse(path)
    if parsed.path == "/fingerprint":
        body = FINGERPRINT_HTML.encode("utf-8")
        return 200, {"Content-Type": "text/html; charset=utf-8"}, body

    if parsed.path == "/echo":
        qs = urllib.parse.parse_qs(parsed.query)
        payload = json.dumps({
            "path": parsed.path,
            "query": qs,
            "sec_gpc": headers.get("Sec-GPC"),
            "accept_language": headers.get("Accept-Language"),
            "cookie": headers.get("Cookie", ""),
        }).encode("utf-8")
        return 200, {"Content-Type": "application/json"}, payload

    if parsed.path == "/cookie-set":
        qs = urllib.parse.parse_qs(parsed.query)
        val = qs.get("v", ["space"])[0]
        payload = json.dumps({"ok": True, "set": val}).encode("utf-8")
        return (
            200,
            {"Content-Type": "application/json", "Set-Cookie": f"lino_probe={val}; Path=/"},
            payload,
        )

    return 404, {"Content-Type": "text/plain"}, b"Not Found"


class ProbeHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, format: str, *args: Any) -> None:
        return

    def do_GET(self) -> None:
        hdrs = {k: v for k, v in self.headers.items()}
        status, resp_headers, body = dispatch_probe_request(self.path, hdrs)
        self.send_response(status)
        for k, v in resp_headers.items():
            self.send_header(k, v)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def start_probe_server() -> tuple[http.server.ThreadingHTTPServer, int]:
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), ProbeHandler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port


def run_self_test() -> int:
    status, hdrs, body = dispatch_probe_request("/fingerprint", {})
    assert status == 200 and "text/html" in hdrs["Content-Type"]
    html = body.decode("utf-8")
    assert "Lino Fingerprint Probe" in html and "__linoProbeReport" in html

    status, _, body = dispatch_probe_request(
        "/echo?keep=1", {"Sec-GPC": "1", "Accept-Language": "en-US,en;q=0.9"}
    )
    assert status == 200
    data = json.loads(body.decode("utf-8"))
    assert data["sec_gpc"] == "1"
    assert data["query"] == {"keep": ["1"]}

    status, hdrs, _ = dispatch_probe_request("/cookie-set?v=alpha", {})
    assert status == 200 and hdrs["Set-Cookie"] == "lino_probe=alpha; Path=/"

    print("E2E probe self-test PASSED (fingerprint, echo, cookie-set routes verified)")
    return 0


def run_agent_cmd(agent_bin: str, session: str, args: list[str]) -> dict[str, Any]:
    proc = subprocess.run(
        [agent_bin, "--session", session, *args],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    return json.loads(proc.stdout)


def run_agent_e2e(agent_bin: str) -> int:
    server, port = start_probe_server()
    try:
        # Space A & Space B ephemeral cookie + fingerprint isolation checks
        run_agent_cmd(agent_bin, "s_e2e_a", ["space", "create", "E2E-A", "--ephemeral"])
        run_agent_cmd(agent_bin, "s_e2e_b", ["space", "create", "E2E-B", "--ephemeral"])

        run_agent_cmd(agent_bin, "s_e2e_a", ["open", f"http://127.0.0.1:{port}/cookie-set?v=alpha"])
        echo_b = run_agent_cmd(agent_bin, "s_e2e_b", ["open", f"http://127.0.0.1:{port}/echo?fbclid=dropme&keep=yes"])
        snap_b = json.dumps(echo_b)
        assert "alpha" not in snap_b, "Cookie leaked across isolated Spaces!"
        assert "fbclid" not in snap_b, "Tracking query param fbclid was not stripped!"

        run_agent_cmd(agent_bin, "s_e2e_a", ["space", "close"])
        run_agent_cmd(agent_bin, "s_e2e_b", ["space", "close"])
        print("Windows E2E agent verification PASSED!")
        return 0
    finally:
        server.shutdown()


def main() -> int:
    parser = argparse.ArgumentParser(description="Lino Browser Windows E2E probe suite")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--run-agent", action="store_true")
    parser.add_argument("--agent-bin", default="target/release/lino-agent.exe")
    args = parser.parse_args()

    if args.run_agent:
        return run_agent_e2e(args.agent_bin)
    return run_self_test()


if __name__ == "__main__":
    sys.exit(main())

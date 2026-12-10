#!/usr/bin/env python3
"""Static dev server for SW Optimizer with the headers required for
multi-threaded WASM (SharedArrayBuffer):

    Cross-Origin-Opener-Policy: same-origin
    Cross-Origin-Embedder-Policy: require-corp

With these headers, `crossOriginIsolated === true` in the browser and
`wasm-bindgen-rayon` (step 5) can spawn workers on a SharedArrayBuffer.

Also proxies `/swarfarm-img/<file>` to SWARFARM static monster icons so the
images load same-origin under COEP `require-corp` (no CORP header needed on
the remote CDN):
    https://swarfarm.com/static/herders/images/monsters/<file>

Usage:
    python3 serve.py            # serves ./dist on http://127.0.0.1:8080
    python3 serve.py --build    # runs `trunk build --release` first
    PORT=9000 python3 serve.py  # custom port
"""

import argparse
import http.server
import os
import socketserver
import subprocess
import sys
import urllib.request

SWARFARM_IMG_BASE = "https://swarfarm.com/static/herders/images/monsters/"
SWARFARM_IMG_PREFIX = "/swarfarm-img/"

DIST = os.path.join(os.path.dirname(os.path.abspath(__file__)), "dist")

COOP = "same-origin"
COEP = "require-corp"
# Under require-corp, same-origin resources are fine by default; we also send
# CORP on our own responses so any cross-origin embedding of assets is explicit.
CORP = "same-origin"


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=DIST, **kwargs)

    def do_GET(self):
        # Proxy SWARFARM monster icons so they are served same-origin (COEP-safe).
        if self.path.startswith(SWARFARM_IMG_PREFIX):
            self.proxy_swarfarm_image()
            return
        super().do_GET()

    def proxy_swarfarm_image(self):
        fname = self.path[len(SWARFARM_IMG_PREFIX):]
        # Prevent path traversal: only allow plain file names.
        if not fname or "/" in fname or ".." in fname:
            self.send_error(400, "bad image name")
            return
        remote = SWARFARM_IMG_BASE + fname
        try:
            req = urllib.request.Request(remote, headers={"User-Agent": "sw-optimizer-dev"})
            with urllib.request.urlopen(req, timeout=15) as resp:
                body = resp.read()
                ctype = resp.headers.get("Content-Type", "image/png")
        except Exception as e:
            self.send_error(502, f"swarfarm proxy error: {e}")
            return
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "public, max-age=86400")
        self.end_headers()
        self.wfile.write(body)

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", COOP)
        self.send_header("Cross-Origin-Embedder-Policy", COEP)
        self.send_header("Cross-Origin-Resource-Policy", CORP)
        # COOP/COEP must also be present on error responses.
        super().end_headers()

    def log_message(self, fmt, *args):
        sys.stderr.write("[serve] " + fmt % args + "\n")

    def guess_type(self, path):
        # Under COEP: require-corp, every response must carry a CORP header
        # (we add it in end_headers) and JS/WASM must be served with the
        # correct MIME type so the browser accepts them as same-origin
        # resources.
        if path.endswith(".js"):
            return "text/javascript"
        if path.endswith(".wasm"):
            return "application/wasm"
        return super().guess_type(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", action="store_true",
                        help="run `trunk build --release` before serving")
    parser.add_argument("--port", type=int,
                        default=int(os.environ.get("PORT", "8080")))
    parser.add_argument("--host", default=os.environ.get("HOST", "127.0.0.1"))
    args = parser.parse_args()

    root = os.path.dirname(os.path.abspath(__file__))
    if args.build:
        print("[serve] ./build.sh (release WITH +atomics + --import-memory for multi-thread) ...")
        subprocess.run([os.path.join(root, "build.sh")], cwd=root, check=True)

    if not os.path.isdir(DIST):
        sys.exit(f"[serve] {DIST} does not exist — run `trunk build` (or --build) first.")

    socketserver.TCPServer.allow_reuse_address = True
    with socketserver.ThreadingTCPServer((args.host, args.port), Handler) as httpd:
        print(f"[serve] serving {DIST} on http://{args.host}:{args.port}")
        print(f"[serve] headers: COOP={COOP}, COEP={COEP}")
        print("[serve] open the URL and check `crossOriginIsolated === true` in devtools")
        httpd.serve_forever()


if __name__ == "__main__":
    main()

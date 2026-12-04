"""Serve deterministic pages for checking persisted profile isolation."""
from http.cookies import CookieError, SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys


class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/health":
            self.send_response(204)
            self.end_headers()
            return
        parts = self.path.split("/")
        if (
            len(parts) == 4 and parts[1] == "extension-report"
            and parts[2] in {"personal", "work"} and parts[3] in {"present", "absent"}
        ):
            (results / f"extension-{parts[2]}.txt").write_text(parts[3], encoding="utf-8")
            self.send_response(204)
            self.end_headers()
            return

        if len(parts) != 3 or parts[2] not in {"personal", "work"}:
            self.send_error(404)
            return
        _, action, profile = parts
        cookie = None
        page = b"<!doctype html><title>DockPanda profile smoke test</title><p>Profile test</p>"
        if action == "seed":
            cookie = f"dockpanda_profile={profile}; Path=/; Max-Age=3600; SameSite=Lax"
        elif action in {"verify", "restart"}:
            parsed = SimpleCookie()
            try:
                parsed.load(self.headers.get("Cookie", ""))
            except CookieError:
                pass
            actual = parsed["dockpanda_profile"].value if "dockpanda_profile" in parsed else "missing"
            (results / f"{action}-{profile}.txt").write_text(actual, encoding="utf-8")
        elif action == "extension":
            page += b"""<script>
window.addEventListener('load', () => setTimeout(() => {
  const mark = document.documentElement.dataset.dockpandaWitness;
  fetch('/extension-report' + location.pathname.slice('/extension'.length)
    + '/' + (mark === 'loaded' ? 'present' : 'absent'));
}, 300));
</script>"""
        else:
            self.send_error(404)
            return
        self.send_response(200)
        if cookie:
            self.send_header("Set-Cookie", cookie)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(page)))
        self.end_headers()
        self.wfile.write(page)
        if cookie:
            (results / f"seed-{profile}.txt").touch()


results = Path(sys.argv[1])
results.mkdir(parents=True, exist_ok=True)
ThreadingHTTPServer(("127.0.0.1", 19341), Fixture).serve_forever()

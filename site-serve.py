"""Local preview of the Wisp website with Vercel's cleanUrls behaviour (/builder -> builder.html).
Usage: python site-serve.py [port]"""
import http.server
import os
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "site")


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=ROOT, **kwargs)

    def translate_path(self, path):
        p = super().translate_path(path)
        if not os.path.exists(p) and os.path.exists(p + ".html"):
            return p + ".html"
        return p

    def do_POST(self):
        # Test helper, off unless WISP_SAVE_DIR is set: POST /__save?name=x.toml writes the body there.
        save_dir = os.environ.get("WISP_SAVE_DIR")
        name = self.path.partition("name=")[2]
        if not save_dir or not self.path.startswith("/__save") or not name or "/" in name or "\\" in name or ".." in name:
            self.send_error(404)
            return
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        with open(os.path.join(save_dir, name), "wb") as f:
            f.write(body)
        self.send_response(204)
        self.end_headers()

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 3900
    http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()

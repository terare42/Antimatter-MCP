# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Serves ui/ in a browser with dev/mock.js in place of the native side. Run in crates/app; takes a port."""
import sys
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent
UI = ROOT.parent / 'ui'
CSP = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'"

class Handler(SimpleHTTPRequestHandler):
    def do_GET(self):
        name = self.path.split('?')[0].lstrip('/') or 'index.html'
        file = ROOT / 'mock.js' if name == 'mock.js' else (UI / name).resolve()
        if name != 'mock.js' and not file.is_relative_to(UI) or not file.is_file():
            return self.send_error(404)
        body = file.read_bytes()
        if name == 'index.html':
            body = body.replace(b'<script src="strings.js"', b'<script src="mock.js"></script>\n<script src="strings.js"')
        self.send_response(200)
        self.send_header('Content-Type', {'.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css'}[file.suffix] + '; charset=utf-8')
        self.send_header('Content-Security-Policy', CSP)
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass

ThreadingHTTPServer(('127.0.0.1', int(sys.argv[1]) if len(sys.argv) > 1 else 8793), Handler).serve_forever()

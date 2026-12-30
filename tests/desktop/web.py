"""Saving a web page and reading it offline, on the real app.

A synthetic site runs on this computer and is stopped before the saved copy is
read. Debug builds reach it only because NOLIVO_ALLOW_LOCAL is set.

Run:  xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/web.py
"""
import base64
import functools
import http.server
import os
import struct
import threading
import zlib

from common import Session, dialog, has, ok

os.environ["NOLIVO_ALLOW_LOCAL"] = "1"


def png(width, height, rgb):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = b"".join(b"\x00" + bytes(rgb) * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


PAGE = """<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><title>دليل تجريبي</title>
<link rel="stylesheet" href="site.css"><script src="evil.js"></script></head><body>
<article><h1>دليل تجريبي للأرشفة</h1><p>هذا نص عربي تجريبي عن حفظ الصفحات وقراءتها دون اتصال، مكتوب للاختبار فقط.
This synthetic-web-marker paragraph is long enough to be treated as the article, with English mixed in,
so the reader view keeps it and drops the menu. Nothing here is real content.</p>
<img src="pic.png" alt="blue square"><p><a href="two.html">الصفحة التالية</a></p>
<img src="missing.png" alt="missing"></article>
<script>document.body.innerHTML = 'SCRIPT RAN';</script></body></html>"""

app = Session("web")
site = app.root / "site"
site.mkdir()
(site / "index.html").write_text(PAGE, encoding="utf-8")
(site / "site.css").write_text("h1 { color: rgb(150, 0, 100) } body { background: #fdf6ee; font-family: serif }")
(site / "pic.png").write_bytes(png(160, 90, (40, 90, 200)))


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(site)))
threading.Thread(target=server.serve_forever, daemon=True).start()
address = f"http://127.0.0.1:{server.server_port}/index.html"

app.env["NOLIVO_ALLOW_LOCAL"] = "1"
app.start(); app.english(); app.setup()
app.nav("Web")
app.type(".capture-url input", address)
app.button("Save page")
app.wait("document.querySelector('.saved-frame')", "saved page", 60)
app.wait(has("Incomplete copy"), "partial notice")
items = app.invoke("list_items")
assert [(i["item_type"], i["title"]) for i in items] == [("web", "دليل تجريبي")]
ok("a page is saved, listed, and its missing picture is reported")

server.shutdown(); server.server_close()


def frame(script):
    """Runs a check inside the isolated frame, which the app itself cannot read."""
    app.req("POST", app.path("/frame"), {"id": {"element-6066-11e4-a52e-4f735466cecf": app.find(".saved-frame")}})
    try:
        return app.js(script)
    finally:
        app.req("POST", app.path("/frame/parent"), {})


assert app.js("return document.querySelector('.saved-frame').contentDocument === null")
assert app.js("return document.querySelector('.saved-frame').getAttribute('sandbox') === ''")
ok("the saved page is sandboxed with no permissions")
app.shot("web-page")
doc = app.js("return document.querySelector('.saved-frame').srcdoc")
assert "<script" not in doc and "SCRIPT RAN" not in doc
assert "data:image/png;base64," in doc and f"src=\"http" not in doc
assert "rgb(150, 0, 100)" in doc
ok("its styles and pictures are inside it; its scripts are not")

app.button("Reader view")
app.wait("document.querySelector('.saved-frame')?.srcdoc.includes('color-scheme')", "reader")
app.shot("web-reader")
ok("reader view")

app.stop(); app.start(); app.unlock()
app.wait("document.querySelector('.sidebar')", "unlocked", 60)
app.nav("Web"); app.wait("document.querySelector('.list-scroll .entry')", "list")
app.click(app.find(".list-scroll .entry"))
app.wait("document.querySelector('.saved-frame')?.srcdoc.includes('synthetic-web-marker')", "after restart")
ok("readable after a restart with the site gone")

app.type(".capture-url input", address); app.button("Save page")
app.wait(has("could not be downloaded"), "offline message", 60)
assert len(app.invoke("list_captures", {"itemId": items[0]["id"]})) == 1
ok("saving again with the site gone fails cleanly and keeps the old copy")

app.js("localStorage.setItem('nolivo.lang','ar'); localStorage.setItem('nolivo.theme','dark'); location.reload()")
app.wait("document.documentElement.dir==='rtl' && document.querySelector('main')", "rtl")
app.nav("الويب"); app.wait("document.querySelector('.list-scroll .entry')", "list")
app.click(app.find(".list-scroll .entry"))
app.wait("document.querySelector('.saved-frame')", "frame"); app.shot("web-ar-dark")
app.size(460, 780); app.shot("web-narrow")
assert app.js("const m = document.querySelector('main'); return m.scrollWidth <= m.clientWidth")
ok("Arabic, dark theme and a narrow window")
assert not app.readable("synthetic-web-marker", "دليل تجريبي")
print("ALL DONE. Screenshots:", app.out)

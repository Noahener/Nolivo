"""The library on the real app: adding files, the built-in viewers, downloads.

All files are generated here; nothing is real content. Needs reportlab and
ffmpeg to make them. The download comes from a server on this computer, which
only a debug build may reach (NOLIVO_ALLOW_LOCAL).

Run:  xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/library.py
"""
import functools
import http.server
import os
import struct
import subprocess
import threading
import wave
import zipfile
import zlib

from reportlab.pdfgen import canvas

from common import Session, dialog, has, ok


def png(width, height, rgb):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = b"".join(b"\x00" + bytes(rgb) * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


os.environ["NOLIVO_ALLOW_LOCAL"] = "1"
app = Session("library")

files = app.root / "files"
files.mkdir()

pdf = canvas.Canvas(str(files / "synthetic-report.pdf"))
for number in (1, 2):
    pdf.setFont("Helvetica", 28)
    pdf.drawString(72, 750, f"Synthetic report, page {number}")
    pdf.showPage()
pdf.save()

with zipfile.ZipFile(files / "synthetic-book.epub", "w") as book:
    book.writestr("mimetype", "application/epub+zip")
    book.writestr("META-INF/container.xml",
                  '<?xml version="1.0"?><container><rootfiles><rootfile full-path="b.opf"/></rootfiles></container>')
    book.writestr("b.opf",
                  '<?xml version="1.0"?><package xmlns:dc="http://purl.org/dc/elements/1.1/"><metadata>'
                  '<dc:title>كتاب تجريبي</dc:title><dc:language>ar</dc:language></metadata><manifest>'
                  '<item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/></manifest>'
                  '<spine><itemref idref="a"/><itemref idref="b"/></spine></package>')
    book.writestr("a.xhtml", "<html><body><h1>الفصل الأول</h1><p>نص الفصل الأول التجريبي synthetic-book-marker</p>"
                             '<img src="p.png"/><script>document.body.textContent="SCRIPT RAN"</script></body></html>')
    book.writestr("b.xhtml", "<html><body><p>second-chapter-text</p></body></html>")
    book.writestr("p.png", png(120, 60, (20, 140, 90)))

(files / "synthetic-picture.png").write_bytes(png(320, 180, (150, 40, 120)))
(files / "synthetic-notes.txt").write_text("سطر تجريبي\nsynthetic-text-marker\n", encoding="utf-8")
with wave.open(str(files / "synthetic-tone.wav"), "wb") as tone:
    tone.setnchannels(1); tone.setsampwidth(2); tone.setframerate(8000)
    tone.writeframes(b"\x00\x10\x00\xf0" * 4000)
subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=320x180:rate=10",
                "-t", "1", "-c:v", "libvpx", str(files / "synthetic-clip.webm")], check=True)
(files / "synthetic-data.bin").write_bytes(bytes(range(256)) * 40)

NAMES = ["synthetic-report.pdf", "synthetic-book.epub", "synthetic-picture.png",
         "synthetic-notes.txt", "synthetic-tone.wav", "synthetic-clip.webm", "synthetic-data.bin"]

app.start(); app.english(); app.setup()
app.nav("Library")
app.wait(has("Your library is empty"), "empty state")
for name in NAMES:
    app.button("Add files"); dialog(str(files / name), "Open|File")
    title = "كتاب تجريبي" if name.endswith(".epub") else name.rsplit('.', 1)[0]
    app.wait(f"[...document.querySelectorAll('.entry-title')].some(e => e.textContent === "
             f"'{title}')", name, 30)
entries = app.invoke("list_library")
assert sorted(e["format"] for e in entries) == ["audio", "epub", "image", "other", "pdf", "text", "video"], entries
ok("seven files added through the native picker and recognised by their content")

app.button("Add files"); dialog(str(files / "synthetic-report.pdf"), "Open|File")
app.wait(has("already in the library"), "duplicate note")
assert len(app.invoke("list_library")) == 7
ok("the same file is not added twice")


def show(name):
    title = "كتاب تجريبي" if name.endswith(".epub") else name.rsplit(".", 1)[0]
    app.click(app.xpath(f"//ol//button[.//span[normalize-space(.)='{title}']]"))


def frame(script):
    app.req("POST", app.path("/frame"), {"id": {"element-6066-11e4-a52e-4f735466cecf": app.find(".book-frame")}})
    try:
        return app.js(script)
    finally:
        app.req("POST", app.path("/frame/parent"), {})


show("synthetic-report.pdf")
app.wait("document.querySelector('canvas[data-drawn=\"1\"]')", "page 1 drawn", 30)
ink = ("const c = document.querySelector('.pdf-sheet canvas'); const d = c.getContext('2d')"
       ".getImageData(0, 0, c.width, c.height).data; let dark = 0;"
       "for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 200 && d[i] < 100) dark++; return dark")
assert app.js(ink) > 200, "the page has no text on it"
app.shot("pdf")
app.click(app.find("button[aria-label='Next']"))
app.wait("document.querySelector('canvas[data-drawn=\"2\"]')", "page 2 drawn")
ok("a PDF is drawn page by page")

show("synthetic-book.epub")
app.wait("document.querySelector('.book-frame')?.srcdoc.includes('synthetic-book-marker')", "chapter")
assert app.js("return document.querySelector('.book-frame').getAttribute('sandbox')") == ""
assert "SCRIPT RAN" not in frame("return document.body.innerText")
assert frame("return document.querySelector('img').naturalWidth") == 120
app.shot("epub")
app.click(app.find("button[aria-label='Next']"))
app.wait("document.querySelector('.book-frame')?.srcdoc.includes('second-chapter-text')", "chapter 2")
ok("an EPUB is read by chapter, with its picture and without its script")

show("synthetic-picture.png")
app.wait("document.querySelector('img.media-view')?.naturalWidth === 320", "picture")
ok("a picture is shown")
show("synthetic-notes.txt")
app.wait("document.querySelector('.text-view')?.textContent.includes('synthetic-text-marker')", "text")
ok("a text file is shown")

# Playback needs the system's GStreamer plugins; without them the app says it
# cannot show the file.
playable = {}
for name, tag in (("synthetic-tone.wav", "audio"), ("synthetic-clip.webm", "video")):
    show(name)
    app.wait(f"document.querySelector('{tag}.media-view')?.readyState >= 1", tag + " can be played", 30)
    playable[tag] = app.js(f"return document.querySelector('{tag}.media-view').duration")
    app.shot(tag)
assert 0.9 < playable["audio"] < 1.1 and 0.8 < playable["video"] < 1.3, playable
ok("sound and video load for playback")

show("synthetic-data.bin")
app.wait(has("no preview for this kind of file"), "fallback")
app.button("Check file")
app.wait(has("exactly as it was stored"), "integrity")
ok("a file without a preview says so, and can be checked")

assert not app.readable("synthetic-book-marker", "synthetic-text-marker", "Synthetic report")
ok("viewing left no readable copy in the app's folders")

show("synthetic-notes.txt")
app.button("Open in another app")
app.wait(has("unencrypted copy"), "warning")
app.click(app.xpath("//dialog//button[normalize-space(.)='Open']"))
opened = app.appdir / "opened"
app.wait("true", "tick")
for _ in range(50):
    if list(opened.rglob("*.txt")):
        break
    import time; time.sleep(0.2)
assert [p.name for p in opened.rglob("*.txt")] == ["synthetic-notes.txt"]
app.button("Lock now")
app.wait("document.querySelector('input[type=password]')", "locked")
assert not opened.exists(), list(opened.rglob("*"))
ok("opening elsewhere warns first, and locking removes the unencrypted copy")

app.unlock(); app.wait("document.querySelector('.sidebar')", "open again", 60)
site = app.root / "site"
site.mkdir()
(site / "paper.pdf").write_bytes((files / "synthetic-report.pdf").read_bytes() + b"\n% another\n")
(site / "page.html").write_text("<p>a page</p>")


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(site)))
threading.Thread(target=server.serve_forever, daemon=True).start()
base = f"http://127.0.0.1:{server.server_port}"
app.nav("Library")
app.type(".capture-url input", base + "/paper.pdf")
app.button("Download file")
app.wait("[...document.querySelectorAll('.entry-title')].some(e => e.textContent === 'paper')", "download", 60)
app.type(".capture-url input", base + "/page.html")
app.button("Download file")
app.wait(has("web page, not a file"), "page refused", 30)
server.shutdown(); server.server_close()
ok("a file is downloaded into the library; a web page is refused")

app.js("const i = document.querySelector('.capture-url input'); i.focus(); i.select()")
app.req("POST", app.path(f"/element/{app.find('.capture-url input')}/clear"), {})
app.type(".capture-url input", "example.com/synthetic-talk")
app.button("Save link")
app.wait("document.querySelector('.saved-origin .badge')?.textContent === 'Saved link'", "link entry", 60)
ok("a link is saved without downloading anything")

app.stop(); app.start(); app.english()
app.wait("document.querySelector('input[type=password]') || document.querySelector('.sidebar')", "after restart")
if app.js("return !!document.querySelector('input[type=password]')"):
    app.unlock(); app.wait("document.querySelector('.sidebar')", "open", 60)
assert len(app.invoke("list_library")) == 9
assert app.invoke("storage_use")["library"] > 0
ok("everything is there after a restart")

app.js("localStorage.setItem('nolivo.lang','ar'); localStorage.setItem('nolivo.theme','dark'); location.reload()")
app.wait("document.documentElement.dir==='rtl' && document.querySelector('main')", "rtl")
app.nav("المكتبة"); app.wait("document.querySelector('.list-scroll .entry')", "list")
show("synthetic-book.epub")
app.wait("document.querySelector('.book-frame')", "frame"); app.shot("library-ar-dark")
show("synthetic-report.pdf")
app.wait("document.querySelector('canvas[data-drawn]')", "pdf ar"); app.shot("library-pdf-ar")
app.size(460, 780)
app.wait("(() => { const c = document.querySelector('.pdf-sheet canvas');"
         "return c && c.offsetWidth <= c.parentElement.clientWidth })()", "page fits a narrow window")
app.shot("library-narrow")
assert app.js("const m = document.querySelector('main'); return m.scrollWidth <= m.clientWidth")
ok("Arabic, dark theme and a narrow window")
print("ALL DONE. Screenshots:", app.out)

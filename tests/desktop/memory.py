"""Memory on the real app, on an encrypted archive with synthetic entries.

The archive is first filled with the app's clock set 400 days back (libfaketime),
so that entries really are old when the app runs with the true time again.
Needs the `faketime` package.

Run:  xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/memory.py
"""
import os

from common import Session, has, ok

FAKETIME = "/usr/lib/x86_64-linux-gnu/faketime/libfaketime.so.1"


def restart_driver(extra):
    """The driver passes its environment to the app."""
    for driver in app.drivers:
        driver.terminate()
        driver.wait()
    app.drivers.clear()
    for name in ("LD_PRELOAD", "FAKETIME", "FAKETIME_DONT_FAKE_MONOTONIC"):
        app.env.pop(name, None)
    app.env.update(extra)
    app.base = app._drive(int(os.environ.get("NOLIVO_E2E_PORT", "4444")))

app = Session("memory")
restart_driver({"LD_PRELOAD": FAKETIME, "FAKETIME": "-400d", "FAKETIME_DONT_FAKE_MONOTONIC": "1"})
app.start(); app.english(); app.setup()


def entry(title, body, tags):
    return app.invoke("create_item", {"input": {
        "title": title, "body": body, "event_date": None, "event_precision": None, "tags": tags}})


first = entry("Balcony garden", "basil seedlings on the balcony", ["garden"])
second = entry("حديقة البلكونة", "بذور الريحان في البلكونة", ["garden"])
third = entry("Seed list", "basil and mint seedlings", ["garden"])
app.invoke("link_items", {"source": first["id"], "target": third["id"], "kind": "related"})
fourth = entry("Watering", "how often to water the basil", [])
app.invoke("link_items", {"source": first["id"], "target": fourth["id"], "kind": "related"})
app.stop()

restart_driver({})
app.start(); app.unlock()
app.wait("document.querySelector('.sidebar')", "unlocked", 60)
app.nav("Memory")
app.wait(has("Entries you linked to it: 2"), "an old linked entry with its reason")
app.wait(has("Last seen"), "how long ago")
app.wait(has("garden"), "topics")
page = app.invoke("memory_page")
assert [s["item"]["id"] for s in page["forgotten"]] == [first["id"]], page
app.shot("memory-en")
ok("a linked entry unseen for a year comes back with reasons; topics on an encrypted archive")

app.button("Not relevant now")
app.wait(has("Removed from suggestions"), "undo offered")
assert app.invoke("memory_page")["forgotten"] == []
app.button("Undo")
app.wait(has("Entries you linked to it: 2"), "back after undo")
ok("dismiss and undo from the page")

app.js("localStorage.setItem('nolivo.lang','ar'); localStorage.setItem('nolivo.theme','dark'); location.reload()")
app.wait("document.documentElement.dir === 'rtl' && document.querySelector('.sidebar')", "rtl")
app.nav("الذاكرة"); app.wait("document.querySelector('.suggestion')", "arabic card")
app.shot("memory-ar-dark")
app.size(460, 780); app.shot("memory-narrow")
widths = app.js("return [document.querySelector('main').scrollWidth, document.querySelector('main').clientWidth]")
assert widths[0] <= widths[1] + 1, widths
app.size(1200, 900)
app.js("localStorage.setItem('nolivo.lang','en'); location.reload()")
app.wait("document.querySelector('.sidebar')", "english again")
ok("Arabic RTL dark and narrow window")

app.invoke("record_open", {"id": first["id"]})
app.invoke("mark_reviewed", {"id": first["id"]})
app.invoke("hide_suggestion", {"id": second["id"]})
app.invoke("dismiss_suggestion", {"id": third["id"]})
page = app.invoke("memory_page")
assert sorted(h["kind"] for h in page["hidden"]) == ["dismissed", "hidden"], page
ok("record, review, hide and dismiss commands")

app.nav("Home"); app.nav("Memory")
app.wait(has("Kept out of suggestions"), "hidden list")
app.button("Allow again")
app.wait("document.querySelectorAll('.hidden-row').length === 1", "one allowed again")
assert len(app.invoke("memory_page")["hidden"]) == 1
ok("allow again from the page")

app.stop(); app.start(); app.unlock()
app.wait("document.querySelector('.sidebar')", "unlocked again", 60)
assert len(app.invoke("memory_page")["hidden"]) == 1
assert len(app.invoke("list_items")) == 4
ok("choices survive restart; no entry was changed or removed")
app.stop()
print("ALL DONE")

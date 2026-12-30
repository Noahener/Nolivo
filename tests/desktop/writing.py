"""Journal and Notes, Markdown, autosave and quick capture, on the real app.

Run:  xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/writing.py
"""
import time

from common import Session, has, ok, xdo

BODY = "## عنوان القسم\n\nنص عربي مع English words.\n\n- [x] done\n- second\n\n[link](https://example.com)"

app = Session("writing")
app.start(); app.english(); app.setup()

app.nav("Notes"); app.button("New note")
app.wait("document.querySelector('.editor-title')", "note editor")
assert not app.js("return !!document.querySelector('.editor-meta select')")
app.type(".editor-title", "Study notes")
# Set as a paste would: typed Enter keys would continue the lists themselves.
app.js("const e = document.querySelector('.editor-body');"
       "Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(e, arguments[0]);"
       "e.dispatchEvent(new Event('input', {bubbles: true}))", BODY)
app.wait("document.querySelector('.editor-bar').innerText.includes('Saved')", "autosaved")
items = app.invoke("list_items")
assert [(i["item_type"], i["body"], i["event_date"]) for i in items] == [("note", BODY, None)]
ok("a new note saves by itself, with its Markdown unchanged and no date")

app.button("Read")
app.wait("document.querySelector('.markdown h3')", "rendered")
assert app.js("return !document.querySelector('.markdown a') && !!document.querySelector('.markdown input[type=checkbox]')")
app.shot("note-read")
app.button("Write")
ok("reading mode renders headings and checklists, with no navigable links")

# Real keystrokes: Enter continues a list, Ctrl+B makes bold.
app.js("const e = document.querySelector('.editor-body'); e.focus(); e.setSelectionRange(e.value.length, e.value.length)")
app.req("POST", app.path(f"/element/{app.find('.editor-body')}/value"), {"text": "\uE007\uE007- one\uE007two"})
time.sleep(1)
value = app.js("return document.querySelector('.editor-body').value")
assert value.endswith("- one\n- two"), repr(value[-60:])
ok("Enter continues a list in the real web view")
app.wait("document.querySelector('.editor-bar').innerText.includes('Saved')", "saved again")

app.nav("Journal"); app.button("New entry")
app.wait("document.querySelector('.editor-meta select')?.value === 'day'", "today by default")
app.type(".editor-body", "A dated journal line")
app.wait("document.querySelector('.editor-bar').innerText.includes('Saved')", "journal autosaved")
assert app.js("return document.querySelectorAll('.list-scroll .entry').length") == 1
ok("a journal entry is dated today, saves by itself and is the only one listed there")

app.nav("Home")
xdo("key", "ctrl+shift+n")
app.wait("document.querySelector('.capture-dialog textarea')", "capture dialog")
app.req("POST", app.path(f"/element/{app.find('.capture-dialog textarea')}/value"), {"text": "captured thought"})
app.shot("capture")
app.click(app.xpath("//dialog//label[contains(., 'Notes')]/input"))
app.click(app.xpath("//dialog//button[@type='submit']"))
app.wait(has("Saved to your notes"), "captured")
assert sorted(i["item_type"] for i in app.invoke("list_items")) == ["journal", "note", "note"]
ok("quick capture from the keyboard saves a note without leaving Home")

app.nav("Notes"); app.wait("document.querySelectorAll('.list-scroll .entry').length === 2", "two notes")
app.type(".list-filter", "عنوان")
app.wait("document.querySelectorAll('.list-scroll .entry').length === 1", "Arabic search in notes")
ok("notes are searched in Arabic")

app.stop(); app.start(); app.unlock()
app.wait("document.querySelector('.sidebar')", "unlocked", 60)
app.nav("Notes"); app.wait("document.querySelectorAll('.list-scroll .entry').length === 2", "after restart")
ok("everything is there after a restart")
app.js("localStorage.setItem('nolivo.lang','ar'); localStorage.setItem('nolivo.theme','light'); location.reload()")
app.wait("document.documentElement.dir==='rtl' && document.querySelector('main')", "rtl")
app.nav("الملاحظات"); app.wait("document.querySelector('.list-scroll .entry')", "notes")
app.js("[...document.querySelectorAll('.list-scroll .entry')].find(e => e.textContent.includes('Study')).click()")
app.wait("document.querySelector('.editor-body')", "editor"); app.shot("note-write-ar")
app.button("قراءة"); app.wait("document.querySelector('.markdown h3')", "rendered"); app.shot("note-read-ar")
app.size(460, 780); app.shot("narrow")
assert app.js("const m = document.querySelector('main'); return m.scrollWidth <= m.clientWidth")
ok("Arabic, light theme and a narrow window")
assert not app.readable("captured thought", "A dated journal line")
print("ALL DONE. Screenshots:", app.out)

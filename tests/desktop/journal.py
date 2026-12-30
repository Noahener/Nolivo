"""Journal, links, search, drafts, trash, upgrade and Arabic, on the real app.

Run:  xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/journal.py
"""
import datetime
import json
import sqlite3

from common import Session, has, ok

app = Session("journal")

# Seed a P1 (v0) archive to prove the upgrade keeps it.
now = datetime.datetime.now()
then = int(now.replace(year=now.year - 2, day=min(now.day, 28) if now.month == 2 else now.day,
                       hour=12).timestamp() * 1000)
db = sqlite3.connect(app.appdir / "nolivo.db")
db.executescript(f"""CREATE TABLE items (id TEXT PRIMARY KEY, item_type TEXT NOT NULL DEFAULT 'journal',
 title TEXT NOT NULL, body TEXT NOT NULL, created_at INTEGER NOT NULL, modified_at INTEGER NOT NULL, deleted_at INTEGER);
 INSERT INTO items VALUES ('old1','journal','أول مرة على البحر','كتبتها من النسخة الأولى. المكتبة القديمة في الإسكندرية كانت هادية.',
 {then},{then},NULL);""")
db.commit()
db.close()

app.start(1200, 800)
app.english()
app.wait(has("Encrypt your existing archive"), "upgrade screen"); app.shot("upgrade")
app.setup("Encrypt my archive")
assert (app.appdir / "nolivo.db").read_bytes()[:15] != b"SQLite format 3"
assert not app.readable("أول مرة على البحر", "المكتبة القديمة")
ok("plaintext archive converted; no readable text left")
app.js("localStorage.setItem('nolivo.theme','dark'); location.reload()")
app.wait("document.querySelector('.quick textarea')", "home")
app.wait(has("أول مرة على البحر"), "upgraded entry on Home (on this day)")
ok("v0 archive upgraded; On This Day shows the old entry")

app.type(".quick textarea", "رجعت للمكتبة القديمة في الإسكندرية النهارده. قرأت عن stoicism.")
app.button("Keep"); app.wait(has("Saved"), "quick entry saved"); ok("quick capture saves")
app.wait(has("Related from the past") + "||" + has("On this day"), "cards")

app.nav("Journal"); app.button("New entry")
app.wait("document.querySelector('.editor-title')", "editor")
app.type(".editor-title", "A quiet morning at the library")
app.type(".editor-body", "Read about stoicism again. The library was quiet, and the sea was visible from the window.")
app.type(".tags input", "stoicism\ue007"); app.type(".tags input", "البحر\ue007")
app.button("Save"); app.wait(has("Saved") + "&& document.querySelectorAll('.entry').length>=3", "saved")
app.wait("document.querySelector('.connections')", "connections panel")
ok("create with tags")

app.type(".connections input[type=search]", "الاسكندريه")
app.wait("document.querySelector('.matches button')", "arabic search in link picker")
app.click(app.find(".matches button"))
app.wait("document.querySelector('.links li')", "linked"); ok("link entries (normalized Arabic lookup)")
app.shot("journal-dark")

# A draft survives leaving the page.
app.type(".editor-body", " Unsaved line.")
app.nav("Home"); app.nav("Journal")
app.wait("document.querySelector('.editor-body')?.value.includes('Unsaved line.')", "draft restored")
ok("unsaved draft is restored")
app.button("Discard changes"); app.wait("!document.querySelector('.editor-body').value.includes('Unsaved')", "discard")

app.button("Move to trash"); app.wait(has("Moved to trash."), "trashed")
app.button("Undo"); app.wait("document.querySelector('.links li')", "restored with link")
ok("trash + undo keeps relations")

app.nav("Explore"); app.type(".search-field input", "مكتبه")
app.wait("document.querySelectorAll('.thread li').length===2", "two arabic results")
ok("search finds the word inside prefixed Arabic words")
app.shot("explore-dark")

app.nav("Home"); app.wait("document.querySelector('.suggestion')", "cards"); app.shot("home-dark")

# "Recently written" comes from the core, newest edit first.
first_recent = "document.querySelector('.page .thread .entry')?.textContent || ''"
app.nav("Journal"); app.wait("document.querySelector('.thread .entry')", "list")
app.js("[...document.querySelectorAll('.thread .entry')].find(e => e.textContent.includes('أول مرة')).click()")
app.wait("document.querySelector('.editor-body')?.value.includes('النسخة الأولى')", "old entry open")
app.type(".editor-body", " سطر جديد."); app.button("Save"); app.wait(has("Saved"), "edited")
app.nav("Home")
app.wait(f"({first_recent}).includes('أول مرة')", "edited entry is first under Recently written")
app.wait("document.querySelectorAll('.page .thread .entry').length <= 4", "at most four")
ok("Home lists the most recently edited entry first")
app.js("localStorage.setItem('nolivo.lang','ar'); localStorage.setItem('nolivo.theme','light'); location.reload()")
app.wait("document.documentElement.dir==='rtl' && document.querySelector('.suggestion')", "rtl")
app.shot("home-ar-light")
app.nav("اليوميات"); app.wait("document.querySelector('.thread .entry')", "list"); app.click(app.find(".thread .entry")); app.wait("document.querySelector('.connections')", "open"); app.shot("journal-ar-light")
ok("Arabic RTL + light theme")
app.size(460, 780); app.shot("narrow")
w = app.js("return [document.querySelector('main').scrollWidth, document.querySelector('main').clientWidth, innerWidth]")
print("narrow widths", w)
leaks = app.readable("stoicism", "الإسكندرية", "A quiet morning", app.recovery, app.PASSWORD)
assert not leaks, leaks
ok("no entry text, password or recovery key readable in any file the app wrote")

print("ALL DONE. Screenshots:", app.out)

"""Backup, restore and recovery on the real app, including the native file dialogs.

Needs xdotool. Run:  xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/backup.py
"""
import glob
import hashlib
import os
import shutil
import subprocess
import sys
import time

from common import APP, Session, dialog, has, ok, xdo

if not shutil.which("xdotool"):
    sys.exit("Not found: xdotool (needed to use the native file dialogs)")

app = Session("backup")
sha = lambda p: hashlib.sha256(open(p, "rb").read()).hexdigest()


def quick(text):
    app.button("Home"); app.wait("document.querySelector('.quick textarea')", "home")
    app.type(".quick textarea", text); app.button("Keep"); app.wait(has("Saved"), "kept")


def titles():
    return sorted(item["body"] for item in app.invoke("list_items"))


app.start()
app.english(); app.shot("setup")
app.setup()
quick("synthetic entry one"); quick("synthetic entry two")
target = f"{app.out}/first.nolivo-backup"
app.button("Backup"); app.button("Back up now…"); dialog(target)
app.wait(has("Backup saved and verified"), "created"); assert os.path.exists(target); ok("backup through the native save dialog")
original = sha(target)

app.button("Back up now…"); dialog(target)
# GTK asks to replace; accept it, to prove the app still refuses.
time.sleep(0.5); xdo("key", "alt+r"); time.sleep(1)
app.wait(has("never overwrites"), "refusal"); assert sha(target) == original; ok("existing backup not overwritten, even after GTK 'Replace'")

app.button("Back up now…"); dialog("", cancel=True)
app.wait("[...document.querySelectorAll('button')].some(b=>b.textContent.trim()==='Back up now…' && !b.disabled)", "idle"); ok("cancelling the dialog does nothing")

app.button("Back up now…"); dialog(f"{app.appdir}/inside.nolivo-backup")
app.wait(has("outside Nolivo's own data folder"), "inside"); ok("app data folder rejected as destination")

quick("synthetic entry three")
app.button("Backup")
bad = f"{app.out}/broken.nolivo-backup"; open(bad, "wb").write(open(target, "rb").read()[:9000])
app.button("Choose a backup file…"); dialog(bad)
app.wait(has("damaged and was not restored") + "||" + has("not a Nolivo backup"), "bad"); assert len(titles()) == 3; ok("damaged file rejected, archive unchanged")

app.button("Choose a backup file…"); dialog(target)
app.wait("document.querySelector('.confirm')", "confirm"); assert app.js("return document.querySelector('.destructive').disabled")
app.shot("confirm-restore")
app.button("Cancel"); assert len(titles()) == 3; ok("confirmation shown; cancel changes nothing")

app.button("Choose a backup file…"); dialog(target)
app.wait("document.querySelector('.confirm')", "confirm"); app.click(app.find(".confirm input")); app.button("Replace my archive")
app.wait(has("Your archive was restored."), "restored")
assert titles() == ["synthetic entry one", "synthetic entry two"], titles()
safety = glob.glob(f"{app.appdir}/safety-backups/before-restore-*"); assert len(safety) == 1
assert open(safety[0], "rb").read(8) == b"NOLIVOB1" and open(target, "rb").read(8) == b"NOLIVOB1"
assert not app.readable("synthetic entry")
ok("restore replaces the archive and keeps an encrypted safety copy")
app.button("Journal"); app.wait("document.querySelectorAll('.thread li').length===2", "journal refreshed"); ok("journal shows restored data")

# A second instance on the same data must not get the archive.
first_sid, first_base = app.sid, app.base
app.base = app.another_driver()
app.start(); app.english(); app.wait(has("another Nolivo window"), "busy")
assert not app.js("return !!document.querySelector('.page button')")
ok("second instance is locked out, no restore offered")
app.stop(); app.base, app.sid = first_base, first_sid; app.stop()

garbage = b"synthetic damage " * 500
open(f"{app.appdir}/nolivo.db", "wb").write(garbage)
app.start(); app.unlock(); app.wait(has("could not be opened"), "recovery"); app.shot("recovery")
assert open(f"{app.appdir}/nolivo.db", "rb").read() == garbage; ok("damaged archive opens the recovery screen, file untouched")
app.button("Choose a backup file…"); dialog(target)
app.wait("document.querySelector('.confirm')", "confirm"); app.click(app.find(".confirm input")); app.button("Replace my archive")
app.wait(has("Your archive was restored."), "recovered")
kept = glob.glob(f"{app.appdir}/safety-backups/damaged-*/nolivo.db"); assert open(kept[0], "rb").read() == garbage
app.button("Open the archive"); app.wait("document.querySelector('.quick textarea')", "app")
quick("synthetic after recovery"); assert len(titles()) == 3; ok("recovered, damaged bytes kept, writing works")
assert sha(target) == original; ok("the chosen backup was never modified")

# A restore that stopped after the replacement was put beside a damaged file.
app.stop()
shutil.copy(f"{app.appdir}/safety-backups/../nolivo.db", f"{app.out}/current.db")
shutil.copy(f"{app.out}/current.db", f"{app.appdir}/nolivo.db.incoming")
open(f"{app.appdir}/nolivo.db", "wb").write(garbage)
open(f"{app.appdir}/nolivo.db-journal", "wb").write(b"old journal")
app.start(); app.unlock(); app.wait("document.querySelector('.quick textarea')", "app")
assert len(titles()) == 3, titles()
assert not os.path.exists(f"{app.appdir}/nolivo.db.incoming")
ok("an interrupted restore is finished at the next start")

# Lock, wrong password, and a crash with unsaved text.
app.nav("Home")
app.type(".quick textarea", "synthetic unsaved thought")
app.button("Lock now"); app.wait(has("Your archive is locked"), "locked"); app.shot("unlock")
assert "synthetic" not in app.js("return document.body.innerText")
app.unlock("not the password"); app.wait(has("That password is not right."), "wrong"); ok("lock hides everything; a wrong password is refused")
app.unlock(); app.wait("document.querySelector('.quick textarea')?.value === 'synthetic unsaved thought'", "draft"); ok("draft survives locking")
subprocess.run(["pkill", "-KILL", "-f", str(APP)]); time.sleep(1.5)
try:
    app.stop()  # release the driver's session for the dead process
except Exception:
    app.sid = None
app.start(); app.unlock(); app.wait("document.querySelector('.quick textarea')?.value === 'synthetic unsaved thought'", "draft after crash")
assert len(titles()) == 3; ok("killed while open: reopens with entries and draft")
assert not app.readable("synthetic entry", "synthetic unsaved", app.PASSWORD, app.recovery)
ok("nothing readable in any file the app wrote")

# Forgotten password.
app.nav("Settings"); app.button("Security & Privacy"); app.shot("security"); app.button("Lock now"); app.wait(has("Your archive is locked"), "locked")
app.button("I forgot my password")
app.fill("Recovery key", app.recovery); app.fill("New password", "a second password"); app.fill("Repeat the new password", "a second password")
app.button("Set the new password and unlock"); app.wait("document.querySelector('.sidebar')", "recovered", 60); ok("recovery key sets a new password")
app.stop()

# A new device: only the backup file and the password it was made with.
other = Session("fresh", port=4460)
app_first, app = app, other
app.start(); app.english()
app.button("Skip")  # past the welcome screen: restoring is offered at the security step
app.button("Choose a backup file…"); dialog(target)
app.fill("Password or recovery key", "wrong wrong wrong"); app.button("Open the backup")
app.wait(has("That password is not right."), "wrong"); app.fill("Password or recovery key", app_first.recovery); app.button("Open the backup")
app.wait("document.querySelector('.confirm')", "confirm"); app.click(app.find(".confirm input")); app.button("Replace my archive")
app.wait("document.querySelector('.onboarding')", "rest of the first run", 60)
app.button("Continue"); app.button("Continue"); app.button("Open Nolivo")
app.wait("document.querySelector('.sidebar')", "open", 60)
assert titles() == ["synthetic entry one", "synthetic entry two"], titles()
app.button("Lock now"); app.unlock(app_first.PASSWORD); app.wait("document.querySelector('.sidebar')", "unlock", 60)
assert not app.readable("synthetic entry")
ok("restored on a fresh device with the recovery key; unlocks with the backup's password")
print("ALL DONE. Screenshots:", app.out)

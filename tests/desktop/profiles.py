"""P7 in the real app: first run, profiles, their isolation, encryption off and on.

All data is synthetic. Run like the other checks (see README.md here).
"""
from common import Session, has, ok

app = Session("profiles")
app.start()
app.english()

# First run.
app.wait(has("Your Life. Your Knowledge. Your Archive."), "welcome"); app.shot("onboarding")
app.button("Get started")
app.fill("Profile name", "Home")
app.button("Continue")
app.button("Continue")
app.wait("document.querySelector('.recovery-key')", "recovery key")
app.recovery = app.js("return document.querySelector('.recovery-key').textContent")
app.fill("New password", app.PASSWORD)
app.fill("Repeat the new password", app.PASSWORD)
app.fill("Type the last 4 characters of the recovery key", app.recovery[-4:])
app.click(app.find(".form .check input"))
app.button("Create my archive")
app.wait("document.querySelector('.onboarding')", "app lock step", 60)
app.button("Continue")
app.button("Continue")
app.button("Open Nolivo")
app.wait("document.querySelector('.sidebar')", "archive open")
ok("first run: welcome, profile name, encryption, lock, appearance")

HOME_WORD, WORK_WORD = "zanzibarhome", "quetzalwork"


def add(title):
    app.invoke("create_item", {"input": {"kind": "note", "title": title, "body": title, "tags": []}})


def found(word):
    return len(app.invoke("search_items", {"query": word, "filter": {}}))


def settings(tab):
    app.nav("Settings")
    app.button(tab)


add(HOME_WORD)
settings("Profiles")
app.fill("Profile name", "Work")
app.button("New profile")
app.wait(has("Switch"), "second profile listed"); app.shot("profiles")
app.button("Switch")
app.wait(has("Continue without encryption"), "new profile starts its own setup", 30)
assert not app.js(f"return {has(HOME_WORD)}"), "the other profile is still on screen"
app.setup()
ok("a second profile is created with its own password and recovery key")

assert found(HOME_WORD) == 0, "search sees the other profile"
assert app.invoke("list_items", {"filter": {}}) == []
add(WORK_WORD)

# Encryption off, restart, on again.
settings("Security & Privacy")
FORM = "//main//form[h2[normalize-space(.)='Turn off encryption']]"
app.req("POST", app.path(f"/element/{app.xpath(FORM + '//input[@type=\'password\']')}/value"), {"text": app.PASSWORD})
app.click(app.xpath(FORM + "//input[@type='checkbox']"))
app.click(app.xpath(FORM + "//button[@type='submit']"))
app.wait(has("This profile is not encrypted"), "encryption off", 90); app.shot("unencrypted")
assert found(WORK_WORD) == 1, "entry lost by decrypting"
assert app.readable(WORK_WORD), "expected a readable archive"
assert not app.readable(HOME_WORD), "the other profile must stay encrypted"
ok("turning encryption off keeps the entries and touches only this profile")

app.stop()
app.start()
# The last used profile opens, and it needs no password now.
app.wait("document.querySelector('.sidebar')", "unencrypted profile opens", 30)
assert found(WORK_WORD) == 1
ok("after a restart the unencrypted profile opens directly")

settings("Security & Privacy")
app.button("Turn on encryption")
app.setup("Encrypt my archive")
assert found(WORK_WORD) == 1, "entry lost by encrypting"
assert not app.readable(WORK_WORD), "readable text left behind after encrypting"
ok("turning encryption on keeps the entries and leaves no readable copy")

app.stop()
app.start()
app.wait(has("Your archive is locked"), "locked after restart", 30); app.shot("locked")
app.wait("document.querySelector('.profile-picker select')", "profile choice while locked")
app.js("const s = document.querySelector('.profile-picker select');"
       "Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value').set.call(s,'default');"
       "s.dispatchEvent(new Event('change',{bubbles:true}))")
app.wait("document.querySelector('.profile-picker select')?.value === 'default'", "switched", 30)
app.unlock()
app.wait("document.querySelector('.sidebar')", "first profile open", 30)
assert found(HOME_WORD) == 1 and found(WORK_WORD) == 0
ok("switching from the lock screen opens the other profile, with only its entries")

settings("Profiles")
app.button("Delete")
app.fill("Type the profile name to confirm", "Work")
app.button("Delete permanently")
app.wait("!document.querySelector('dialog')", "dialog closed", 30)
assert len(app.invoke("list_profiles")["profiles"]) == 1
assert not list((app.appdir / "profiles").glob("*"))
assert found(HOME_WORD) == 1
ok("deleting a profile removes its folder and nothing else")

settings("Appearance")
app.click(app.xpath("//main//label[normalize-space(.)='Dark']/input"))
app.click(app.xpath("//main//label[normalize-space(.)='Teal']/input"))
app.shot("appearance-dark")
settings("About Nolivo")
app.wait(has("Licensed under MPL-2.0."), "credits"); app.shot("about")
app.size(820, 900); app.shot("about-narrow")
app.js("localStorage.setItem('nolivo.lang','ar'); location.reload()")
app.wait("document.documentElement.dir === 'rtl' && document.querySelector('.sidebar, .alone')", "arabic", 30)
if app.js("return !!document.querySelector('.sidebar')"):
    app.click(app.xpath("//nav//button[normalize-space(.)='الإعدادات']"))
    app.button("الملفات الشخصية")
app.shot("arabic")
print("ALL PASS", app.out)

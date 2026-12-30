"""An archive made by an earlier build, opened by this one. Nothing may be lost.

NOLIVO_OLD is the older binary (build the previous version and copy it aside).
All data is synthetic.
"""
import os
import sys
from pathlib import Path

import common
from common import Session, has, ok

new = common.APP
old = Path(os.environ.get("NOLIVO_OLD", ""))
if not old.is_file():
    sys.exit("Set NOLIVO_OLD to the binary of the version being upgraded from")

common.APP = old
app = Session("upgrade")
app.start(); app.english(); app.setup()
for title in ("synthetic entry one", "تدوينة تجريبية"):
    app.invoke("create_item", {"input": {"kind": "note", "title": title, "body": title, "tags": ["kept"]}})


def snapshot():
    return sorted((i["title"], i["body"]) for i in app.invoke("list_items", {"filter": {}}))


before = snapshot()
assert len(before) == 2, before
app.stop()

common.APP = new
app.start()
app.wait(has("Your archive is locked"), "old archive asks for its password", 30)
assert not app.js(f"return {has('Welcome to Nolivo')}"), "an existing archive saw onboarding"
app.unlock()
app.wait("document.querySelector('.sidebar')", "open", 30)
assert snapshot() == before, snapshot()
assert len(app.invoke("search_items", {"query": "synthetic", "filter": {}})) == 1
profiles = app.invoke("list_profiles")
assert [p["id"] for p in profiles["profiles"]] == ["default"], profiles
ok("the old archive opens as the first profile with every entry, without onboarding")
print("ALL PASS", app.out)

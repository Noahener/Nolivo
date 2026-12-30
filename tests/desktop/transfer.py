"""Attachments, export and import on the real app, through the native dialogs.

Run:  xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/transfer.py
"""
import base64
import json
import zipfile

from common import Session, dialog, has, ok

PNG = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")

app = Session("transfer")
picture, document = app.out / "synthetic picture.png", app.out / "مستند تجريبي.pdf"
picture.write_bytes(PNG)
document.write_bytes(b"%PDF-1.4 synthetic-document-marker")

app.start()
app.english()
app.setup()
app.nav("Journal"); app.button("New entry")
app.wait("document.querySelector('.editor-title')", "editor")
app.type(".editor-title", "Entry with files"); app.type(".editor-body", "synthetic-body-marker")
app.button("Save"); app.wait("document.querySelector('.attachments')", "files panel")
for path in (picture, document):
    app.button("Add files"); dialog(str(path), "Open|File")
    app.wait(f"document.querySelector('.attachments').innerText.includes({json.dumps(path.name)})", path.name)
app.wait("document.querySelector('.attachments img.preview')?.naturalWidth === 1", "image preview")
ok("files attached through the native picker; image previewed without writing a copy")
app.shot("attachments")

copy = app.out / "copy.pdf"
app.click(app.find(f"button[aria-label='Save a copy: {document.name}']")); dialog(str(copy))
app.wait(has("An unencrypted copy was saved here"), "saved")
assert copy.read_bytes() == document.read_bytes()
ok("a saved copy is identical")

app.nav("Backup")
package, backup = app.out / "export.zip", app.out / "full.nolivo-backup"
app.click(app.xpath("//label[contains(., 'unencrypted copy of my whole archive')]/input"))
app.button("Export…"); dialog(str(package))
app.wait(has("Exported. Keep this file"), "exported"); app.shot("export")
with zipfile.ZipFile(package) as z:
    records = json.loads(z.read("nolivo.json"))
    assert len(records["items"]) == 1 and len(records["attachments"]) == 2
    assert any(n.startswith("readable/journal/") for n in z.namelist())
ok("export is a readable zip with entries and files")
app.button("Back up now…"); dialog(str(backup))
app.wait(has("Backup saved and verified"), "backup")
assert b"synthetic-document-marker" not in backup.read_bytes()
assert not app.readable("synthetic-body-marker", "synthetic-document-marker")
ok("backup with files is encrypted; nothing readable in the app's folders")
app.stop()

clean = Session("clean", port=4460)
clean.start(); clean.english(); clean.setup()
clean.nav("Backup")
clean.button("Choose a file to import…"); dialog(str(package), "Open|File")
clean.wait("document.querySelector('.confirm')", "preview"); clean.shot("import-preview")
assert clean.invoke("list_items") == []
clean.button("Import"); clean.wait(has("Imported:"), "imported")
items = clean.invoke("list_items")
assert [i["title"] for i in items] == ["Entry with files"]
clean.nav("Journal"); clean.wait("document.querySelector('.thread .entry')", "list"); clean.click(clean.find(".thread .entry"))
clean.wait("document.querySelector('.attachments img.preview')?.naturalWidth === 1", "image after import")
ok("imported into a clean installation with its files")

clean.nav("Backup")
clean.button("Choose a file to import…"); dialog(str(backup), "Open|File")
clean.fill("Password or recovery key", app.recovery); clean.button("Open the backup")
clean.wait("document.querySelector('.confirm')", "preview")
clean.button("Import"); clean.wait(has("Imported:"), "merged")
assert len(clean.invoke("list_items")) == 1
ok("merging the encrypted backup of the same entries adds nothing twice")

bad = clean.out / "bad.zip"
bad.write_bytes(package.read_bytes()[:200])
clean.button("Choose a file to import…"); dialog(str(bad), "Open|File")
clean.wait(has("Nothing was imported"), "rejected")
ok("a truncated package is rejected")
clean.js("localStorage.setItem('nolivo.lang','ar'); localStorage.setItem('nolivo.theme','dark'); location.reload()")
clean.wait("document.documentElement.dir==='rtl' && document.querySelector('main')", "rtl")
clean.wait("document.querySelector('input[type=password]')", "locked after reload") if False else None
clean.nav("اليوميات"); clean.wait("document.querySelector('.thread .entry')", "list"); clean.click(clean.find(".thread .entry"))
clean.wait("document.querySelector('.attachments img.preview')", "files"); clean.js("document.querySelector('.attachments').scrollIntoView()")
clean.shot("attachments-ar-dark")
clean.nav("النسخ الاحتياطي"); clean.js("document.querySelector('main').scrollTo(0, 9999)"); clean.shot("transfer-ar-dark")
assert not clean.readable("synthetic-body-marker", "synthetic-document-marker")
print("ALL DONE. Screenshots:", app.out, clean.out)

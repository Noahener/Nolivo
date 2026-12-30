"""Run through keychain.sh, which provides a throwaway secret store."""
from common import Session, has, ok

app = Session("keychain")
app.start()
app.english()
app.setup()
assert app.invoke("keychain_status") == {"available": True, "remembered": False}
ok("secret store found; off by default")
app.stop()

app.start()
app.wait(has("Your archive is locked"), "locked")
app.wait("document.querySelector('.form .check input')", "remember box")
assert not app.js("return document.querySelector('.form .check input').checked")
app.click(app.find(".form .check input"))
app.unlock()
app.wait("document.querySelector('.sidebar')", "open", 60)
app.stop()

app.start()
app.wait("document.querySelector('.sidebar')", "opened without a password", 60)
ok("remembered device opens without the password")
app.button("Lock now")
app.wait(has("Your archive is locked"), "locked")
app.wait("document.querySelector('.form .check input')?.checked", "box reflects the stored key")
ok("locking by hand stays locked; the box shows that the device is remembered")
app.click(app.find(".form .check input"))
app.unlock()
app.wait("document.querySelector('.sidebar')", "open", 60)
assert app.invoke("keychain_status")["remembered"] is False
app.stop()

app.start()
app.wait(has("Your archive is locked"), "locked again")
ok("unticking forgets the key")
assert not app.readable(app.PASSWORD, app.recovery)
print("ALL DONE.")

"""Shared setup for the desktop checks: the real app, driven through WebDriver.

Safety: the app is pointed at a new temporary folder, and nothing is touched
until the app is seen to be using it. Linux only, because that redirection
(XDG_DATA_HOME) has no equivalent that these scripts can rely on elsewhere.
"""
import atexit
import base64
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

if not sys.platform.startswith("linux"):
    sys.exit("Linux only: on other systems the app would open your real archive. "
             "Use docs/platform-verification.md instead.")

REPO = Path(__file__).resolve().parents[2]
APP = Path(os.environ.get("NOLIVO_APP", REPO / "target" / "debug" / "nolivo"))
DRIVER = os.environ.get("TAURI_DRIVER") or shutil.which("tauri-driver") \
    or str(Path.home() / ".cargo" / "bin" / "tauri-driver")

for path, hint in ((APP, "build it: npx tauri build --debug --no-bundle"),
                   (Path(DRIVER), "install it: cargo install tauri-driver --locked")):
    if not Path(path).is_file():
        sys.exit(f"Not found: {path}\nTo fix, {hint}")


class Session:
    """One scratch folder, and the app running against it."""

    PASSWORD = "synthetic password 1"

    def __init__(self, name, port=None):
        self.root = Path(tempfile.mkdtemp(prefix=f"nolivo-desktop-{name}-"))
        self.data = self.root / "data"
        self.appdir = self.data / "com.nolivo.app"
        self.out = self.root / "out"
        for folder in (self.appdir, self.out, self.root / "config", self.root / "cache"):
            folder.mkdir(parents=True)
        self.env = dict(os.environ,
                        XDG_DATA_HOME=str(self.data),
                        XDG_CONFIG_HOME=str(self.root / "config"),
                        XDG_CACHE_HOME=str(self.root / "cache"),
                        WEBKIT_DISABLE_COMPOSITING_MODE="1", LANG="en_US.UTF-8",
                        GTK_USE_PORTAL="0", NO_AT_BRIDGE="1")
        self.drivers = []
        self.sid = None
        self.recovery = None
        self.base = self._drive(port or int(os.environ.get("NOLIVO_E2E_PORT", "4444")))
        atexit.register(self.close)
        print("scratch folder:", self.root, flush=True)

    def _drive(self, port):
        self.drivers.append(subprocess.Popen(
            [DRIVER, "--port", str(port), "--native-port", str(port + 1)],
            env=self.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        time.sleep(2)
        return f"http://127.0.0.1:{port}"

    def another_driver(self):
        """A second driver, to start a second copy of the app."""
        return self._drive(int(os.environ.get("NOLIVO_E2E_PORT", "4444")) + 2)

    def req(self, method, path, body=None):
        request = urllib.request.Request(
            self.base + path, method=method,
            data=None if body is None else json.dumps(body).encode(),
            headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(request, timeout=90) as response:
                return json.load(response)["value"]
        except urllib.error.HTTPError as error:
            raise RuntimeError(error.read().decode()[:600]) from error

    def start(self, width=1200, height=900):
        capabilities = {"alwaysMatch": {"tauri:options": {"application": str(APP)}}}
        self.sid = self.req("POST", "/session", {"capabilities": capabilities})["sessionId"]
        # The app creates its lock file at startup. No lock file here means it
        # is using some other folder, possibly a real archive: stop at once.
        end = time.time() + 10
        while not (self.appdir / "nolivo.lock").exists():
            if time.time() > end:
                self.stop()
                sys.exit("ABORTED: the app is not using the scratch folder.")
            time.sleep(0.1)
        self.size(width, height)
        self.wait("document.querySelector('main')", "loaded")

    def stop(self):
        self.req("DELETE", f"/session/{self.sid}")
        self.sid = None
        time.sleep(1.5)

    def close(self):
        if self.sid:
            try:
                self.stop()
            except Exception:
                pass
        for driver in self.drivers:
            driver.terminate()

    # --- the encrypted archive ---
    def english(self):
        self.js("localStorage.setItem('nolivo.lang','en'); location.reload()")
        time.sleep(1)
        self.wait("document.querySelector('main')", "reloaded")

    def fill(self, label, text):
        self.wait("[...document.querySelectorAll('label')]"
                  f".some(l => l.textContent.trim() === {json.dumps(label)})", label)
        element = self.xpath(f"//input[@id=//label[normalize-space(.)='{label}']/@for]")
        self.req("POST", self.path(f"/element/{element}/clear"), {})
        self.req("POST", self.path(f"/element/{element}/value"), {"text": text})

    def setup(self, button="Create my archive"):
        """First run or upgrade, through the screens a person sees."""
        self.wait("document.querySelector('.onboarding, .form, .page')", "first screen")
        first_run = self.js("return !!document.querySelector('.onboarding')")
        if first_run:
            self.button("Skip")
        self.button("Continue")
        self.wait("document.querySelector('.recovery-key')", "recovery key")
        self.recovery = self.js("return document.querySelector('.recovery-key').textContent")
        self.fill("New password", self.PASSWORD)
        self.fill("Repeat the new password", self.PASSWORD)
        self.fill("Type the last 4 characters of the recovery key", self.recovery[-4:])
        self.click(self.find(".form .check input"))
        self.button(button)
        if first_run:
            self.wait("document.querySelector('.onboarding')", "after setup", 60)
            self.button("Continue")   # app lock
            self.button("Continue")   # appearance
            self.button("Open Nolivo")
        self.wait("document.querySelector('.sidebar')", "archive open", 60)

    def unlock(self, password=None):
        self.fill("Password", password or self.PASSWORD)
        self.button("Unlock")

    def invoke(self, command, args=None):
        """Calls a core command, to check what the app really holds."""
        answer = self.req("POST", self.path("/execute/async"), {"script":
            "const done = arguments[arguments.length - 1];"
            f"window.__TAURI_INTERNALS__.invoke('{command}', arguments[0]).then(v => done({{v}}), e => done({{e}}))",
            "args": [args or {}]})
        assert "e" not in answer, answer
        return answer["v"]

    def readable(self, *needles):
        """Files the app wrote that contain any of these texts."""
        found = []
        for folder in (self.data, self.root / "config", self.root / "cache"):
            for path in folder.rglob("*"):
                if path.is_file():
                    content = path.read_bytes()
                    found += [(str(path), n) for n in needles
                              if n.encode() in content or n.encode("utf-16-le") in content]
        return found

    # --- the page ---
    def path(self, suffix):
        return f"/session/{self.sid}{suffix}"

    def js(self, script, *args):
        return self.req("POST", self.path("/execute/sync"), {"script": script, "args": list(args)})

    def wait(self, condition, what, timeout=20):
        end = time.time() + timeout
        while time.time() < end:
            if self.js(f"return !!({condition})"):
                return
            time.sleep(0.15)
        raise AssertionError(f"timeout: {what}\n" + self.js("return document.body.innerText")[:900])

    def _element(self, using, value):
        found = self.req("POST", self.path("/element"), {"using": using, "value": value})
        return next(iter(found.values()))

    def find(self, css):
        return self._element("css selector", css)

    def xpath(self, expression):
        return self._element("xpath", expression)

    def click(self, element):
        self.req("POST", self.path(f"/element/{element}/click"), {})

    def type(self, css, text):
        self.req("POST", self.path(f"/element/{self.find(css)}/value"), {"text": text})

    def button(self, text):
        label = json.dumps(text, ensure_ascii=False)
        self.wait("[...document.querySelectorAll('button')]"
                  f".some(b => b.textContent.trim() === {label})", text)
        self.click(self.xpath(f"//button[normalize-space(.)={label}]"))

    def nav(self, text):
        self.click(self.xpath(f"//nav//button[normalize-space(.)='{text}']"))

    def size(self, width, height):
        self.req("POST", self.path("/window/rect"), {"width": width, "height": height})

    def shot(self, name):
        time.sleep(0.5)
        image = self.req("GET", self.path("/screenshot"))
        (self.out / f"{name}.png").write_bytes(base64.b64decode(image))


def has(text):
    return f"document.body.innerText.includes({json.dumps(text)})"


def ok(message):
    print("PASS", message, flush=True)


def xdo(*a): return subprocess.run(["xdotool", *a], capture_output=True, text=True).stdout.split()
def dialog(path, title_re="Save|Open|File", cancel=False):
    """Fills in the native GTK file dialog."""
    for _ in range(100):
        ids = xdo("search", "--onlyvisible", "--name", title_re)
        if ids: break
        time.sleep(0.2)
    assert ids, "no native dialog appeared"
    time.sleep(0.8)
    xdo("windowfocus", "--sync", ids[-1])
    if cancel:
        xdo("key", "Escape")
    else:
        if not xdo("search", "--onlyvisible", "--name", "Save"):
            xdo("key", "ctrl+l"); time.sleep(0.3)
        xdo("key", "ctrl+a"); xdo("type", "--delay", "15", path); time.sleep(0.5); xdo("key", "Return")
    time.sleep(1)

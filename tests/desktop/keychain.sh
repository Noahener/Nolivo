#!/bin/sh
# "Keep unlocked on this device" against a real Secret Service (Linux), with a
# throwaway keyring. Needs gnome-keyring, dbus, xvfb.  Run: sh tests/desktop/keychain.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
HOME=$(mktemp -d)
export HOME
export TAURI_DRIVER="${TAURI_DRIVER:-$(command -v tauri-driver || echo /root/.cargo/bin/tauri-driver)}"
unset XDG_RUNTIME_DIR
exec dbus-run-session -- sh -c '
  printf "throwaway" | gnome-keyring-daemon --unlock --components=secrets >/dev/null
  xvfb-run -a -s "-screen 0 1600x1000x24" python3 "$0/keychain.py"
' "$here"

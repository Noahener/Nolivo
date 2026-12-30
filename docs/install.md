# Installation

## Supported platforms

| Platform | State of 1.0.0 |
| --- | --- |
| Linux x86_64 (WebKitGTK 4.1) | Automated tests and desktop checks run. Tested in a cloud container with a virtual display, not on physical desktops |
| Windows 10/11 | Built by the workflow and started on a real computer; **otherwise untested** |
| macOS | **Not built or tested** |

## Linux

Debian, Ubuntu and relatives (needs `libwebkit2gtk-4.1`, installed by apt):

    sudo apt install ./Nolivo_1.0.2_amd64.deb

Fedora and relatives: `sudo dnf install ./Nolivo-1.0.2-1.x86_64.rpm` (not
installation tested). Sound and video playback need GStreamer plugins. "Keep
unlocked on this device" needs a Secret Service such as GNOME Keyring or KWallet.

## Windows

Build on Windows (see the README), or run the manual `build` workflow on GitHub
and download its artifact. Run the installer from `bundle\nsis` or `bundle\msi`.
Installers are **not code signed**, so SmartScreen will warn. Try it with test
entries first and go through [platform-verification.md](platform-verification.md).

## First run

Nolivo explains itself, then asks for an optional profile name, whether to
encrypt (the default), the app lock time and the appearance. Keep the recovery
key somewhere away from the computer.

## Upgrading

Install the new version over the old one. The data folder is not part of the
program and is not touched by installing. Your existing archive becomes the
first profile, without moving any file. Older database versions are upgraded
when opened, after a safety copy. Make a backup before upgrading anyway.

An older Nolivo cannot open an archive that a newer one has upgraded.

## Uninstalling

Removing the program keeps the data folder. Delete the folder yourself if you
want the data gone (see the README for its location).

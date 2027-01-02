# Changelog

The version is in `Cargo.toml`. Each release has one section here; it becomes the text
of the GitHub release.

## 0.1.2 (2027-01-02)

Fixes from the first days of daily use, and Windows programs that start.

- Windows programs run on a newer Wine with DXVK and the graphics card: programs built on
  Chromium or Qt WebEngine, Yandex Telemost among them, open and draw. A program that
  hangs after a crash is closed with a notification, the dock ends any Windows program
  with all it started, and its windows sit under its icon.
- Tray icons of Windows and other X11 programs appear in the bar; left and right click
  reach them.
- The minimise button of windows works.
- Dock captions stay in place: none, open programs or all, in the settings.
- Bluetooth speakers stay connected, switch to music quality by themselves and follow
  the volume slider. The quick panel picks the microphone too, and the volume shows on
  the screen when it changes.
- The keyring unlocks at login: browsers and Electron programs stop asking for its
  password.
- Lights: brightness dims every colour, and a picker offers any colour. Fan and strip
  LEDs on motherboard headers light up.
- Notifications stay on the screen they came to and open smoothly.
- Flathub browsers can make themselves the default browser.
- `veylctl update` works on systems with added packages too: it updates through
  rpm-ostree and keeps them.
- make is installed, for projects that start their containers through a Makefile.

## 0.1.1 (2027-01-01)

One system for every PC, and the first round of fixes from daily use.

- One installer and one system for every PC: it finds its drivers by itself (NVIDIA,
  AMD, Intel and others). Printers and scanners work without setup. Installed NVIDIA
  systems keep updating under their old name.
- Lock screen: starts in the keyboard layout of the last unlock, with a button to switch
  it. The login screen shows the layout too.
- Windows: drag to the top to maximise, to a side for half the screen. Keep any window on
  top with Super+Shift+T; picture-in-picture always stays on top.
- Dock: hovering shows the open windows of a program; the desktops view lists the windows
  of each desktop. Picture-in-picture belongs to its browser.
- Settings: Default apps (browser and every file type), Lights (RGB profiles through
  OpenRGB), clipboard history switch.
- Super+V shows what was copied and pastes it again. Passwords are never kept.
- Agents: Auto, Ask and Strict modes for each chat; Auto and Ask reach the whole computer
  and ssh. Messages can be sent while the agent works.
- Ptyxis replaces foot as the one terminal; GNOME Text Editor for text files.
- Copying from Bitwarden and other programs that use arboard pastes everywhere.
- Windows installers no longer ask to close programs that are not open. A running task
  can be stopped from its card. Mac programs and other packages get a clear answer.
- Bluetooth devices are trusted when connected, so speakers stay connected.
- `veylctl update --check` says whether a new version is waiting.

## 0.1.0 (2027-01-01)

First version.

- Desktop with dock, launcher, settings, lock screen and an agent (Claude Code).
- Gestures with the thumb button of Logitech MX Master mice.
- Linux programs from Flathub, Windows programs with Wine.
- Installer that works without a network, with disk encryption. It keeps disks with
  Windows write-protected.
- Two images: `standard` for Intel and AMD graphics, `nvidia` for NVIDIA cards.
- Signed updates of the whole system and a way back to the previous one.
  `veylctl update --check` says whether one is waiting.

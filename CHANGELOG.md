# Changelog

The version is in `Cargo.toml`. Each release has one section here; it becomes the text
of the GitHub release.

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

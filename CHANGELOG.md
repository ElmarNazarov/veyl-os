# Changelog

The version is in `Cargo.toml`. Each release has one section here; it becomes the text
of the GitHub release.

## 0.1.0 (not released yet)

First version.

- Desktop with dock, launcher, settings, lock screen and an agent (Claude Code).
- Gestures with the thumb button of Logitech MX Master mice.
- Linux programs from Flathub, Windows programs with Wine.
- Installer that works without a network, with disk encryption. It keeps disks with
  Windows write-protected.
- Two images: `standard` for Intel and AMD graphics, `nvidia` for NVIDIA cards.
- Signed updates of the whole system and a way back to the previous one.
  `veylctl update --check` says whether one is waiting.

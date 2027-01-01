<div align="center">

# Veyl OS

**A calm Linux desktop with AI agents built in.**

[![Latest version](https://img.shields.io/github/v/release/ElmarNazarov/veyl-os?label=version&color=9DD9F3&labelColor=10253A)](https://github.com/ElmarNazarov/veyl-os/releases/latest)
[![Release build](https://img.shields.io/github/actions/workflow/status/ElmarNazarov/veyl-os/release.yml?label=release%20build&labelColor=10253A)](https://github.com/ElmarNazarov/veyl-os/actions/workflows/release.yml)
[![Fedora 45](https://img.shields.io/badge/based%20on-Fedora%2045-84DBC0?labelColor=10253A)](https://fedoraproject.org)
[![Downloads](https://img.shields.io/github/downloads/ElmarNazarov/veyl-os/total?color=F2CB91&labelColor=10253A)](https://github.com/ElmarNazarov/veyl-os/releases)

<img src="docs/media/desktop.svg" alt="The Veyl desktop: a terminal snapped to the left half, a chat with Claude Code on the right asking to approve a change, clipboard history and the dock with window previews" width="100%">
Runs Linux and Windows programs. Finds its own drivers. Every change an agent makes can
be seen and undone.

[Download](https://github.com/ElmarNazarov/veyl-os/releases/latest) ·
[Install guide](docs/install.md) ·
[Mac](docs/mac.md) ·
[What's new](CHANGELOG.md) ·
[Hardware](docs/hardware.md)

</div>

> [!WARNING]
> Veyl is young. Back up everything important before you install it, and keep Windows
> or macOS next to it until you are sure.

---

## See it in action

The picture above plays through a normal minute in Veyl:

1. **Drag a window to the side** and it fills that half of the screen.
2. **Ask an agent** in plain words. While it works, the island at the top shows what it
   is doing, with a Stop button.
3. **Approve the change** it asks about. It lands in the journal, one click to undo.
4. **Super+V** opens everything you copied; Enter pastes it back.
5. **Point at the dock** to see the windows of an app, on every desktop.

Updating is one command, checked against the Veyl signature:

<img src="docs/media/update.svg" alt="A terminal: veylctl update --check finds a new version, veylctl update downloads it, after a restart Veyl is up to date" width="100%">

## Why Veyl

| | |
|---|---|
| 🤖 **Agents that do the work** | Ask Claude Code or Codex in plain words. Choose per chat: **Auto** does it all and only asks about your choices, **Ask** checks every change with you, **Strict** keeps the agent inside one project. Send more messages while it works. |
| ↩️ **Nothing is final** | Every action is written to a journal and can be undone. A whole system update can be rolled back with one command, or from the start menu. |
| 🪟 **Windows programs too** | Double-click an `.exe` or `.msi`. It runs in Wine, in its own sandbox, with a Stop button if it hangs. |
| 🧩 **Drivers find themselves** | One system for every PC: NVIDIA, AMD, Intel and the rest are detected at start. Printers and scanners work without setup. |
| 🖥️ **A desktop that stays out of the way** | Glass bar and dock, several desktops, drag a window to the top to maximise or to a side for half the screen, picture-in-picture always on top, clipboard history on **Super+V**. |
| 🔒 **Safe by design** | Updates are signed and checked before they install. The installer write-protects disks with Windows on them. The system itself is read-only, so it can't break by accident. |

## What you need

| | Minimum | Recommended |
|---|---|---|
| **Processor** | 64-bit Intel or AMD (x86-64), 4 cores | Intel Core 10th gen or newer, AMD Ryzen 3000 or newer |
| **Memory** | 8 GB | 16 GB; 32 GB for virtual machines and big games |
| **Disk** | 64 GB | SSD with 128 GB or more |
| **Graphics** | Any Intel, AMD or NVIDIA | AMD or Intel; NVIDIA GeForce GTX 16xx, RTX 20xx or newer |
| **Firmware** | 64-bit UEFI | UEFI; Secure Boot may stay on |
| **For the install** | USB stick of 8 GB | USB 3 stick, charger connected |

The system itself takes about **15 GB**: the current version plus the previous one, kept
so you can go back. The rest of the disk is yours. Installing needs no network; agents
and updates do.

**Mac:** Apple M1 or M2 (also Pro, Max, Ultra), 8 GB memory, 70 GB free. M3 starts
without graphics acceleration; M4 and newer don't start yet, because Apple publishes no
documentation and support comes from the [Asahi Linux](https://asahilinux.org) project.

## Install in 5 steps

1. **Download** the installer from the [latest release](https://github.com/ElmarNazarov/veyl-os/releases/latest).
   Large installers come in parts; join them:
   ```bat
   :: Windows
   copy /b veyl-0.1.1-x86_64.iso.part1 + veyl-0.1.1-x86_64.iso.part2 veyl.iso
   ```
   ```sh
   # Linux or macOS
   cat veyl-*.iso.part? > veyl.iso
   ```
   Compare the checksum with `SHA256SUMS` from the same release.
2. **Write it to a USB stick** with [Fedora Media Writer](https://fedoraproject.org/workstation/download),
   [Rufus](https://rufus.ie) in **DD mode**, or [Ventoy](https://www.ventoy.net) (copy the file).
3. **Start from the stick:** press F8, F11 or F12 at power-on and choose the USB entry
   marked UEFI.
4. **Pick the disk** in *Installation Destination*. Disks with Windows are protected and
   not even listed. Installing next to Windows on the same disk works too, see the guide.
5. **Restart and create your user** on the Veyl login screen. With NVIDIA and Secure Boot,
   confirm the key once on the blue screen (password `veyl`).

The full, careful guide with every screen: **[docs/install.md](docs/install.md)**. On a
Mac: **[docs/mac.md](docs/mac.md)**.

## Versions and updates

Veyl updates as one piece: the whole system is replaced by the new version, checked
against the Veyl signature, and starts at the next restart. Your files and settings stay.

```sh
veylctl update --check   # is a new version waiting?
veylctl update           # download it; it starts after a restart
veylctl rollback         # go back to the version before
```

| | |
|---|---|
| **Current version** | **0.1.1**: drivers for every PC, agent modes, clipboard history, window snapping, lighting and more. See [what's new](CHANGELOG.md). |
| **Releases** | Every version is on the [releases page](https://github.com/ElmarNazarov/veyl-os/releases) with its installer and notes. |
| **Numbering** | `0.MINOR.PATCH`: a new minor version brings features, a patch brings fixes. Before 1.0, anything may still change. |
| **What changed** | [CHANGELOG.md](CHANGELOG.md), also the text of each release. |
| **Signed** | Installed systems accept only versions signed with the Veyl key. |
| **Your choice** | Nothing updates in the background. You decide when. |

Making a release: [docs/release.md](docs/release.md).

## Build it yourself

```sh
bash dev/run.sh cargo test --workspace   # tests, in the build container
bash image/build.sh iso                  # the installer, in output/veyl.iso
bash image/run-vm.sh                     # try it in a virtual machine
```

Needs Docker (or Podman) and about 40 GB of free disk.

| Folder | What is inside |
|---|---|
| `crates/` | The daemon `veyld`, the command `veylctl`, agents, actions and the journal (Rust) |
| `shell/` | The desktop: bar, dock, settings, lock screen, chat (QML, Quickshell) |
| `image/` | The system image, installer and Mac version |
| `docs/` | Guides, protocol and design |

## Status

Early development. See [hardware.md](docs/hardware.md) for what has been tried, and tell
us what works on yours.

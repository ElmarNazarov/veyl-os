# Install Veyl on a Mac

Veyl for Mac is the Veyl desktop on top of [Fedora Asahi Remix][asahi] 45. It is
installed **beside macOS**. macOS stays and is needed: the firmware of the Mac is updated
and repaired from there.

**No version has been tested on a real Mac yet.** Have a backup before you start. Veyl
is not a product of the Asahi Linux or Fedora projects; do not report its problems there.

## 1. What you need

| | |
|---|---|
| Mac | Any Mac with M1 or M2 (also Pro, Max, Ultra). M3 has no graphics acceleration yet, so the desktop does not start well there. M4 and newer do not work. |
| macOS | 13.5 or newer; from 14.0 or 14.1 update first |
| Free space | at least 61 GB, better 110 GB, see below |
| Time | about an hour, with a fast network and the charger connected |

**Free space on a 256 GB Mac.** Look at System Settings, General, Storage. The installer
always leaves 38 GB free for updates of macOS. On top of that:

- 23 GB is the least Veyl accepts. It fills up quickly.
- 70 GB is a good size, with room for programs and projects. The first start also makes a
  swap file of 12 GB, but only if 24 GB are free.

So free about 110 GB in macOS first. If that is not possible, Veyl is too big for this Mac.

**8 GB of memory** is enough for the desktop, a browser and an agent. It is not enough for
large games: they run in an emulator that needs memory of its own.

## 2. Before you start, in macOS

1. **Make a backup with Time Machine** on an external disk, and disconnect that disk.
   The installer makes the partition of macOS smaller. An error there can cost all data.
2. Install the updates of macOS and restart.
3. Know the password of your macOS user. It must be an administrator.

## 3. Install

Open the Terminal in macOS and run the command from the release page of Veyl:

```sh
curl -fL ADDRESS/install | sh
```

`ADDRESS` is where Veyl is published. There is none before the first release, see
[Publishing](#publishing).

The command downloads the official installer of Asahi Linux and checks it. The installer
asks everything itself, and nothing is answered for you:

1. It shows the partitions. Choose **r**, "Resize an existing partition to make space".
2. It asks for the new size of **macOS**, not of Veyl. For 70 GB for Veyl, subtract 70 GB
   from the size it shows. The Mac can seem frozen for some minutes. Do not turn it off.
3. Choose **f**, "Install an OS into free space", then **Veyl OS**.
4. For the size, press Enter to use all the free space. Press Enter for the name, too.
5. **Read the last page and take a photo of it.** The Mac turns off, and one step is left.

The second step, exactly as the installer says:

1. Wait 25 seconds after the screen went dark.
2. Press the power button **once and hold it** until "Loading startup options" appears.
3. Choose **Veyl OS**. If it asks for a volume to recover, choose your macOS.
4. Follow the text. It asks for your macOS user and password, more than once. The lower
   security it mentions is only for Veyl, macOS keeps its own.

If the Mac restarts again and again, or wants to reinstall macOS, the button was not held
correctly. Turn it off and repeat from 1. Nothing is lost.

## 4. First start

Veyl asks for the first user on its login screen. Then connect to the Wi-Fi, open a
terminal and run:

```sh
sudo timedatectl set-timezone Europe/Moscow   # yours: timedatectl list-timezones
sudo dnf upgrade                              # then restart
```

The second command matters: the installed kernel is some weeks old.

## 5. Choose between Veyl and macOS

The Mac starts Veyl first from now on.

- **Once:** turn it off, hold the power button, choose the system.
- **Always:** in the same list hold **Option** and click "Always Use". Or in macOS: System
  Settings, General, Startup Disk.

FileVault and your files in macOS are not touched. Veyl cannot read them.

## 6. What does not work

State of the [Asahi list for M2][m2] of 16 November 2026. The Mac itself:

| Part | |
|---|---|
| Touch ID | does not work, use the password |
| Monitor on a USB-C port | does not work. HDMI does, on the Macs that have it |
| Thunderbolt docks and disks | adapters do not work. Ordinary USB devices do |
| Video encoder, ProRes | do not work, the processor does it |
| Sleep | works, but uses more battery than in macOS |

Built-in screen, keyboard, touchpad, Wi-Fi, Bluetooth, speakers, microphones, camera,
graphics and USB work according to that list.

Veyl:

| Part | |
|---|---|
| Windows programs (`.exe`, `.msi`) | do not run. Veyl says so when you open one |
| Steam | not from the search of Veyl. `sudo dnf install steam` in a terminal gets the version of Asahi Linux. Most games need [16 GB of memory][games], and Asahi [advises against][x86] complex games with 8 GB |
| Programs from Flathub | only those made for ARM. The search shows no others |
| Other systems (virtual machines) | cannot be created |
| Return to the previous version | not possible. Updates are ordinary packages, and the start menu keeps older kernels |
| Size of the memory compression | set up by Fedora Asahi Remix, not changed in the settings |

## 7. Updates

`sudo dnf upgrade`, or the update button in the settings, updates everything except Veyl
itself. A new Veyl is one file: `sudo dnf install ./veyl-<version>.aarch64.rpm`.

## 8. Remove Veyl

There is no uninstaller. The commands below delete partitions, so make a backup first and
compare every number. Do not use the Disk Utility program for this.

1. Start macOS and make it the default system, see part 5.
2. In the Terminal run `diskutil list internal`. Between the big macOS container and the
   last partition there are four that belong to Veyl. Example, **your numbers differ**:

   ```
   2:        Apple_APFS Container disk3        180.0 GB   disk0s2   <- macOS, keep
   3:        Apple_APFS Container disk4          2.5 GB   disk0s3   <- Veyl
   4:               EFI EFI - VEYL             524.3 MB   disk0s4   <- Veyl
   5:  Linux Filesystem                          1.1 GB   disk0s5   <- Veyl
   6:  Linux Filesystem                         66.0 GB   disk0s6   <- Veyl
   7: Apple_APFS_Recovery Container disk2        5.4 GB   disk0s7   <- NEVER delete
   ```

   **Never delete `Apple_APFS_ISC` (the first) and `Apple_APFS_Recovery` (the last).**
   Without them the Mac does not start.
3. Delete the four. For the example:

   ```sh
   diskutil apfs deleteContainer disk4
   diskutil eraseVolume free free disk0s4
   diskutil eraseVolume free free disk0s5
   diskutil eraseVolume free free disk0s6
   ```

4. Give the space back to macOS: `diskutil apfs resizeContainer disk0s2 0`

More in the [partitioning notes of Asahi Linux][partitions].

## When something goes wrong

| You see | Do this |
|---|---|
| "resize request is below the APFS-system-imposed minimal container size" | Old Time Machine snapshots hold the space. `tmutil listlocalsnapshots /` shows them, `tmutil thinlocalsnapshots / 999999999999 4` removes them. |
| "Storage system verify or repair failed" | The disk of macOS has errors. Do not continue. Repair it with First Aid from the recovery system. |
| The installation stopped in the middle | Start macOS, run the command again and choose **p** to repeat the second step. |
| macOS starts instead of Veyl | See part 5. |
| Veyl is missing in the list after an update to macOS 27 | Run the command again and choose **7**, "Fix macOS 27 boot picker compatibility". New installations have this [fix][macos27]. |
| Text login instead of the desktop | Sign in and follow the text on the screen. |

## Publishing

For the maintainer. `image/mac/build.sh` makes the folder `mac/publish` in the output
folder: `install`, `installer_data.json`, `installer/` and `os/`. It must be reachable
unchanged below one address, which is a setting of the build:

```sh
VEYL_VERSION=0.1.0 VEYL_MAC_URL=https://the.address/mac image/mac/build.sh
```

- The server must answer `HEAD` and byte ranges (`Accept-Ranges: bytes`), because the
  installer reads the system in pieces. The file in `os/` has 1.9 GB. A file of a
  GitHub release must stay under 2 GB, so it may soon not fit, and the installer cannot
  join parts.
- Asahi Linux [asks][policy] others to host the installer and images themselves and not
  to send their users to its support. Statistics of Asahi stay off.
- The names and logos of Fedora and Asahi Linux are not used for Veyl. `packages.txt`
  lists the packages with their licenses; some licenses ask to offer the source code.
- The package `veyl` has no signature yet, and there is no repository for it. With a key
  and a repository, `dnf upgrade` would also update Veyl.

To try it before a release, serve the folder in your own home network and run on the Mac,
with the address of that computer:

```sh
docker run --rm -p 8000:80 -v "$PWD/publish:/usr/share/nginx/html:ro" nginx:alpine
curl -fL http://192.168.1.10:8000/install | VEYL_MAC_URL=http://192.168.1.10:8000 sh
```

[asahi]: https://asahilinux.org/fedora/
[m2]: https://asahilinux.org/docs/platform/feature-support/m2/
[x86]: https://docs.fedoraproject.org/en-US/fedora-asahi-remix/x86-support/
[games]: https://asahilinux.org/2024/10/aaa-gaming-on-asahi-linux/
[partitions]: https://asahilinux.org/docs/sw/partitioning-cheatsheet/
[macos27]: https://asahilinux.org/2026/06/progress-report-7-1/
[policy]: https://asahilinux.org/docs/alt/policy/

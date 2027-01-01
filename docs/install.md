# Install Veyl on a computer

Veyl is early software. No version has been tested on real hardware yet, see
[hardware.md](hardware.md). Have a backup of everything important on the computer,
also of disks you do not plan to touch.

## 1. Choose the installer

There is one installer for every PC: Intel, AMD or NVIDIA graphics, also two of them in
a laptop. Veyl finds the drivers by itself at every start: Mesa for Intel and AMD, the
NVIDIA driver for GeForce GTX 16xx, RTX 20xx and newer, and the free nouveau driver for
older NVIDIA cards (slow, not for games). See [hardware.md](hardware.md).

A Mac with an Apple processor (M1, M2) has its own version: see [mac.md](mac.md).

You need a USB stick of 8 GB or more (it is erased) and a disk of at least 64 GB for
Veyl. An external SSD works; use a USB 3 port. A second USB stick is too slow.

## 2. Before you start, in Windows

1. **Save the BitLocker recovery key.** Windows 11 often encrypts its disk without
   asking. Open <https://account.microsoft.com/devices/recoverykey> and keep the key
   outside this computer. Windows can ask for it after a change in the firmware
   settings, for example of Secure Boot.
2. Turn off Fast Startup: Control Panel, Power Options, "Choose what the power buttons
   do". Then shut down fully, with Shift held while you click "Shut down".
3. Write the installer to the USB stick with
   [Fedora Media Writer](https://fedoraproject.org/workstation/download) ("Select .iso
   file") or with Rufus in **DD mode**. Copying the file to the stick does not work.

If the installer was downloaded in parts, join them first and compare the checksum with
the one in `SHA256SUMS`:

```bat
copy /b veyl-0.2.0-x86_64.iso.part1 + veyl-0.2.0-x86_64.iso.part2 + veyl-0.2.0-x86_64.iso.part3 veyl.iso
certutil -hashfile veyl.iso SHA256
```

Name all parts there are. On Linux: `cat *.part? > veyl.iso` and `sha256sum veyl.iso`.

## 3. Start the installer

1. Connect the disk for Veyl and the USB stick.
2. Turn the computer on and press the key for the boot menu, usually F8, F11 or F12.
   Choose the USB stick, the entry with "UEFI" if there are two.
3. Leave the first line selected: **Install Veyl (disks with Windows are protected)**.

The picture is plain and may have a low resolution. That is on purpose: the installer
uses the basic screen of the firmware, which works with every graphics card.

A USB stick with **Ventoy** works, too: copy the ISO to it, choose it in the menu of Ventoy and
then **Boot in normal mode**.

## 4. Choose the disk

Open **Installation Destination**. Each disk is shown with its maker and model, size
and short name, for example `Samsung PSSD T7`, `931.51 GiB`, `sda`.

- A disk that Windows starts from is **not in the list**. The installer makes it
  read-only before it opens, so nothing on it can change.
- Other disks, also data disks of Windows, are in the list. Check model and size.
- Click the disk for Veyl. Only the disk with a check mark is used. If more than one
  has a mark, click the others to clear it.
- **Encrypt my data** protects the disk with a password that is asked at every start.
  Nobody can recover a forgotten password. The question at the start is plain text, and
  a line "Failed to start systemd-cryptsetup" next to it is harmless: type the password.
- Click **Done**. If the disk is not empty, the installer lists what is on it, and you
  decide what to delete. Without your choice nothing is deleted.

Then **Begin Installation**. It takes a few minutes and needs no network.

To replace Windows, choose the third line of the start menu, **ALLOW ERASING a disk with
Windows**. All disks are in the list then, and nothing is protected.

### Next to Windows on the same disk

Veyl can use the free space of the disk that Windows starts from. Both stay installed.

1. In Windows, back up the disk and save the BitLocker key. In Disk Management, delete or
   shrink a partition, so that there are at least 40 GB **unallocated**. Leave the small
   EFI partition, the recovery partition and `C:` alone.
2. Start the installer with the third line, **ALLOW ERASING a disk with Windows**. The
   write protection is off then, so check every step.
3. Choose the disk and click **Done**. Veyl goes into the free space. If the installer
   offers to delete partitions, there is not enough free space: cancel and go back to 1.

Veyl uses the EFI partition of Windows and only adds its own folder there.

## 5. First start

Take out the USB stick when the computer restarts.

**The user.** Veyl asks for the first user on its own login screen. The installer does
not ask for one.

**Secure Boot with NVIDIA.** If the computer has an NVIDIA card of the GTX 16xx generation
or newer and Secure Boot is on, a blue screen "Perform MOK management" appears once. The NVIDIA driver is signed by the Universal Blue project, and your computer
does not know that key yet:

1. Press any key within 10 seconds, choose **Enroll MOK**, **Continue**, **Yes**.
2. Password: `veyl`. It only confirms that you are at the computer.
3. Choose **Reboot**.

This lets the computer load every kernel module signed with that key. If you do not want
that, turn off Secure Boot in the firmware settings (BitLocker may then ask Windows for
its recovery key), or use the computer without the NVIDIA driver.

If you missed the blue screen, there is no desktop but a readable text login. After you
sign in, it shows the commands to try again. Computers without such an NVIDIA card need
nothing here.

## 6. Back to Windows

The installer does not change the Windows disk or its boot entry. It adds one entry for
Veyl to the firmware, and the computer starts Veyl first from then on.

- **Once:** press the boot menu key and choose "Windows Boot Manager".
- **Always:** put "Windows Boot Manager" first in the boot order of the firmware settings.
- **Without the Veyl disk** connected, the computer starts Windows by itself.

Choose Windows in the firmware menu, not in the menu of Veyl. That keeps BitLocker calm.

If the clock in Windows is wrong afterwards: Settings, Time & language, "Sync now".

To remove Veyl, start Windows and delete the partitions of the Veyl disk in Disk
Management. Check model and size there too.

## 7. Updates

`veylctl update --check` says whether a new version is waiting; it changes nothing.
`veylctl update` gets the new version. It works after a restart. `veylctl rollback`
returns to the previous one; it is also the second line of the start menu. The system
accepts only versions signed by Veyl. Systems installed from the former `nvidia`
installer get the same image as all others.

An installer made before the first release cannot update by itself; see "Systems
installed before the key" in [release.md](release.md).

## When something goes wrong

| You see | Do this |
|---|---|
| The USB stick does not start | Write it again in DD mode. Try another port. |
| No picture in the installer | Choose the second line, text mode. |
| Your disk is missing in the list | It has Windows on it, see part 4. |
| Text login instead of the desktop | Sign in and follow the text on the screen. |
| Black screen after the start menu | In the start menu press `e`, add ` nomodeset` to the line that begins with `linux`, press Ctrl+X. You get the text login. |

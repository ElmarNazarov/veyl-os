# Hardware

Three levels, and nothing is in the first one yet.

- **Tested**: somebody installed Veyl on this hardware and used it.
- **Expected to work**: the image has the driver and the firmware. Not tried.
- **Not supported**: known not to work, or left out on purpose.

## Tested

No real computer yet. Only the former `nvidia` installer in a virtual machine (QEMU, UEFI
with Secure Boot): installation next to a disk that looks like a Windows disk, which stayed
the same byte for byte; encryption; the confirmation of the NVIDIA key; the first start
with and without a graphics driver. The virtual machine has no NVIDIA card, Wi-Fi or
sound, so it says nothing about them or about sleep. The installer for every PC, which
finds the drivers by itself, was not tried yet.

## Expected to work

One image for every x86 PC. It has all the drivers below and picks them at every start,
nothing to choose or install.

| Part | What |
|---|---|
| Processor | Intel Core of the 10th generation and newer, Core Ultra; AMD Ryzen 3000 and newer. Microcode updates are included. DDR5 needs nothing special. |
| Graphics | Intel UHD, Iris Xe, Arc; AMD Radeon RX 5000 and newer, and the graphics inside Ryzen (Mesa) |
| Graphics | NVIDIA GeForce GTX 16xx, RTX 20xx, 30xx, 40xx, 50xx (Turing and newer): the NVIDIA driver starts only when such a card is there |
| Two graphics chips | Intel or AMD with one of these NVIDIA chips |
| Video decoding | Intel and NVIDIA. AMD: only formats without patent limits, so usually not H.264 and H.265 |
| Wi-Fi, Bluetooth | Intel (also older ones), MediaTek MT76xx and MT79xx, Realtek, Qualcomm Atheros, Broadcom brcmfmac |
| Sound | HD Audio, USB, laptops with Intel or AMD sound processors (SOF), Cirrus amplifiers |
| Laptop | battery, power profiles, screen brightness, touchpad |
| Mouse | Logitech MX Master, 2S, 3 and 3S: gestures with the thumb button, over Bluetooth or a Bolt or Unifying receiver. Tried only with an emulated 3S (`dev/mouse-test.sh`). |
| Disks | NVMe, SATA, USB |
| Printers, scanners | On the network with AirPrint, IPP Everywhere or eSCL, and on USB with IPP over USB: they appear by themselves. Older ones through the drivers of Gutenprint, HPLIP (HP), foo2zjs, SpliX (Samsung) and Brother P-touch. Older USB printers may need to be added once with `lpadmin`. |
| Firmware updates | fwupd looks for them once a day (LVFS) and installs nothing by itself: `fwupdmgr get-updates`, `fwupdmgr update`. |

Newest hardware may need a newer kernel than the image has. It comes with updates.

## Limited

- **NVIDIA GTX 10xx, 9xx and older.** The current driver no longer supports them. Veyl
  runs them with the free nouveau driver: a picture, but slow, and not for games. Some
  have only the text login.
- **NVIDIA (GTX 16xx and newer) with Secure Boot** needs one confirmation at the first
  start, see
  [install.md](install.md).
- **Without a graphics driver** (unknown card, module refused) there is no desktop, only
  a readable text login that says what to do.

## Not supported

- Computers without UEFI (BIOS or "Legacy/CSM" start only).
- 32-bit processors, and ARM computers in this image. Macs with Apple processors have
  their own version, see [mac.md](mac.md).
- Fingerprint readers and automatic screen rotation: nothing is set up for them.
- Broadcom Wi-Fi that needs the `wl` driver, as in older Intel Macs.

## Tell us

After an installation, note the model, processor, graphics, the Veyl version and what does not work, and move the entry to "Tested".

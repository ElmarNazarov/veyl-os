# Hardware

Three levels, and nothing is in the first one yet.

- **Tested**: somebody installed Veyl on this hardware and used it.
- **Expected to work**: the image has the driver and the firmware. Not tried.
- **Not supported**: known not to work, or left out on purpose.

## Tested

No real computer yet. Only the `nvidia` installer in a virtual machine (QEMU, UEFI with
Secure Boot): installation next to a disk that looks like a Windows disk, which stayed the
same byte for byte; encryption; the confirmation of the NVIDIA key; the first start with
and without a graphics driver. The virtual machine has no NVIDIA card, Wi-Fi or sound, so
it says nothing about them or about sleep. The `standard` installer was not tried yet.

## Expected to work

| Part | What | Image |
|---|---|---|
| Processor | Intel Core of the 10th generation and newer, Core Ultra; AMD Ryzen 3000 and newer. Microcode updates are included. DDR5 needs nothing special. | both |
| Graphics | Intel UHD, Iris Xe, Arc; AMD Radeon RX 5000 and newer, and the graphics inside Ryzen | both |
| Graphics | NVIDIA GeForce GTX 16xx, RTX 20xx, 30xx, 40xx, 50xx (Turing and newer) | `nvidia` |
| Two graphics chips | Intel or AMD with one of these NVIDIA chips | `nvidia` |
| Video decoding | Intel and NVIDIA. AMD: only formats without patent limits, so usually not H.264 and H.265 | both |
| Wi-Fi, Bluetooth | Intel, MediaTek MT79xx, Realtek, Qualcomm Atheros | both |
| Sound | HD Audio, USB, laptops with Intel or AMD sound processors (SOF) | both |
| Laptop | battery, power profiles, screen brightness, touchpad | both |
| Mouse | Logitech MX Master, 2S, 3 and 3S: gestures with the thumb button, over Bluetooth or a Bolt or Unifying receiver. Tried only with an emulated 3S (`dev/mouse-test.sh`). | both |
| Disks | NVMe, SATA, USB | both |

Newest hardware may need a newer kernel than the image has. It comes with updates.

## Limited

- **NVIDIA GTX 10xx, 9xx and older.** The current driver no longer supports them. The
  `standard` image runs them with the free nouveau driver: a picture, but slow, and not
  for games. Some have only the text login.
- **NVIDIA with Secure Boot** needs one confirmation at the first start, see
  [install.md](install.md).
- **Without a graphics driver** (unknown card, module refused) there is no desktop, only
  a readable text login that says what to do.

## Not supported

- Computers without UEFI (BIOS or "Legacy/CSM" start only).
- 32-bit processors, and ARM computers. Macs with M1 or M2 have their own version, see
  [mac.md](mac.md).
- Fingerprint readers and automatic screen rotation: nothing is set up for them.
- Broadcom Wi-Fi that needs the `wl` driver, as in older Intel Macs.

## Tell us

After an installation, note the model, processor, graphics, the installer (`standard` or
`nvidia`) and what does not work, and move the entry to "Tested".

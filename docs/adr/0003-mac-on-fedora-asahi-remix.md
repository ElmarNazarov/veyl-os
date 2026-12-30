# ADR 0003: Macs use Fedora Asahi Remix with a Veyl package

Date: 2026-12-31. Status: accepted.

**Context.** Veyl should install beside macOS on a Mac with an M2 processor. ADR 0001
uses a bootc image, which is built for PCs only.

**Decision.** On a Mac, Veyl is the official Minimal image of Fedora Asahi Remix 45
with an RPM package on top, installed by the official Asahi Linux installer.

**Why not bootc.** The kernel, m1n1 and U-Boot packages exist for Fedora 45, but:
- the only bootc images are [unofficial and experimental][images] and need a Fedora
  Asahi Remix that is installed first;
- updating m1n1, U-Boot and the device tree with the image is an [open issue][boot].
  A community image does it with own scripts and a [second restart][second].

**Consequences.**
- Updates are ordinary packages. There is no rollback of the system, and Veyl says so.
- Windows programs are refused. Fedora has no Wine package for aarch64, and Asahi
  [supports Windows programs only through Steam][x86]. Steam runs in a small virtual
  machine with 4K pages; Asahi advises against complex games with 8 GB of memory.
- Differences live in `image/mac/` and `crates/veyl-actions/src/platform.rs`.
- Asahi [asks others][policy] to host their own installer and images.
- The name and logo of Fedora are not used, see the [Remix rules][remix].

Look at bootc again when Fedora Asahi Remix publishes such an image itself.

[images]: https://github.com/fedora-asahi-remix-atomic-desktops/images
[boot]: https://github.com/fedora-asahi-remix-atomic-desktops/images/issues/2
[second]: https://github.com/OliRafa/silverblue-asahi/blob/main/docs/asahi.md
[x86]: https://docs.fedoraproject.org/en-US/fedora-asahi-remix/x86-support/
[policy]: https://asahilinux.org/docs/alt/policy/
[remix]: https://fedoraproject.org/wiki/Remix

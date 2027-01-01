# Releases

One run of `.github/workflows/release.yml` builds, signs and publishes a version: one
image for every x86 PC on ghcr.io and a GitHub release with its installer. It starts
only by hand. It has never been run so far.

The image is published under two names with the same digest:

- `veyl-os`, the name of the image.
- `veyl-os-nvidia`, a name kept for compatibility. Until 0.1.0 there was a separate NVIDIA
  image, and systems installed from it follow this name. They get the same image. The
  policy on installed systems accepts a signature only for the name it was made for, so
  `image/publish.sh` signs the digest once for each name.

## Once, before the first release

1. **Create the signing key** on your own computer: `bash dev/signing-key.sh`. It asks
   for a password, keeps the private part in `~/veyl-signing-key/` and copies the public
   part to `image/files/usr/share/veyl/keys/veyl-os.pub`. Without skopeo it uses podman.
2. **Keep `veyl-os.private` and its password in a safe place**, for example a password
   manager. Whoever has both can publish updates that every Veyl computer accepts. If the
   key is lost, installed systems cannot be updated any more and must be installed again.
3. Commit `image/files/usr/share/veyl/keys/veyl-os.pub`. Until then, installed systems
   refuse all updates. For systems installed before it, see "Systems installed before the
   key" below.
4. On GitHub: Settings, Environments, new environment `release`. Allow only the branch
   `main`, add yourself as a required reviewer if your plan offers it, and add two
   environment secrets: `VEYL_SIGNING_KEY` (the text of `veyl-os.private`) and
   `VEYL_SIGNING_PASSWORD`.
5. After the first release make the packages `veyl-os` and `veyl-os-nvidia` public
   (Package settings, Change visibility). Installed systems download without an account.
   The repository itself may stay private. GitHub gives a private repository a limited
   number of free build minutes per month, and one release builds the image with its
   installer.

The images contain programs of others (NVIDIA driver, Claude Code, Wine). Check that you
may pass them on before you make anything public.

## Each release

1. Set the version in `Cargo.toml` under `[workspace.package]`. It is the only place.
   Run `bash dev/run.sh cargo check`, so that `Cargo.lock` follows.
2. Add a section `## <version> (<date>)` to `CHANGELOG.md`.
3. Merge to `main`. Install the new ISO in a virtual machine: `image/install-test.sh`.
4. Actions, `release`, Run workflow, and type the version to confirm.

The workflow stops if the version is not confirmed, is already released, has no
changelog, or if the NVIDIA modules do not match the kernel. The last one means that one
of the two sources is some hours behind; start it again later.

The tag `latest` of both names moves only after the image is built and signed under both
and the installer is ready. Installed systems
see it with `veylctl update --check`, get it with `veylctl update` and go back with
`veylctl rollback`.

**A bad release:** installed systems that already have it use `veylctl rollback`. For the
others, point `latest` back; the old image keeps its signature:

```sh
for name in veyl-os veyl-os-nvidia; do
  skopeo copy --preserve-digests docker://ghcr.io/elmarnazarov/$name:0.1.0 docker://ghcr.io/elmarnazarov/$name:latest
done
```

## Systems installed before the key

Their system has no public key, so they refuse every update. Once, after the first
release, give them the key through `/etc`, which stays writable. With `veyl-os.pub`
copied to the computer:

```sh
sudo install -D -m 644 veyl-os.pub /etc/veyl/keys/veyl-os.pub
sudo sed -i 's|/usr/share/veyl/keys/veyl-os.pub|/etc/veyl/keys/veyl-os.pub|' /etc/containers/policy.json
veylctl update
```

The changed `/etc/containers/policy.json` is kept by later updates. Installing again
from a new installer works too.

## How installed systems check updates

- `/etc/containers/policy.json` accepts `veyl-os` and `veyl-os-nvidia` from ghcr.io only
  with a signature of the key above, and rejects unknown sources by default.
- The installer records that the system follows `veyl-os`. Older systems follow
  `veyl-os-nvidia`; both names always point to the same image.

## Another processor architecture

An aarch64 image would need its own build job with its own runner and image name. Parts
of `image/Containerfile` that exist only for x86 are separate steps with a comment: Wine,
the PC firmware and the NVIDIA driver. Macs with Apple processors are built separately,
see `image/mac/`.

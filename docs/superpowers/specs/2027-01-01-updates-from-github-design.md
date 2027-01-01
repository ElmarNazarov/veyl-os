# Updates from GitHub

> **Changed on 2027-01-01:** the owner chose approach 2, releases only through the
> manual `release.yml`. Nothing is published on a merge. Built: `veylctl update --check`,
> `dev/signing-key.sh`, and a one-time way for systems installed before the key
> (`docs/release.md`).

## Why

The owner is moving to Veyl as their own system. A change merged on GitHub should reach
every installed Veyl computer through one terminal command, `veylctl update`, with no
new install.

## Today

- `veylctl update` runs `bootc upgrade` and follows `ghcr.io/elmarnazarov/<image>:latest`
  (`image/build.sh`, `image/files/usr/libexec/veyl/system-image`).
- Installed systems accept only images signed with `/usr/share/veyl/keys/veyl-os.pub`
  (`image/files/etc/containers/policy.json`). That key does not exist yet, so every
  update is refused. A system installed without the key can never update and has to be
  installed again.
- `latest` moves only when someone starts `release.yml` by hand, and it has never run.
  `image.yml` builds on each merge to `main` and publishes nothing.

## Goals

- Every merge to `main` that changes the system builds both images (standard, NVIDIA),
  signs them and moves `latest`. Installed systems get it with `veylctl update`, and it
  is active after a restart. `veylctl rollback` stays the way back.
- `veylctl update --check` only says whether a newer version is waiting. It changes
  nothing and needs no password.
- The steps only the owner can do on their own computer and on GitHub are written down
  in `docs/release.md`: create the key, add the secrets, make the packages public.

## Non-goals

- Automatic updates in the background. The user decides when to update.
- A second channel (stable or beta). There is one: `latest`.
- Installers (ISO) on every merge. They stay in the manual `release.yml`.

## Anti-goals

- An unsigned or half-built image under `latest`. Both variants are built and signed
  before `latest` moves, the same rule as in `release.yml`.
- The private key in the repository or in a log.

## Approaches

1. **Publish on each merge to `main` (chosen).** `image.yml` signs and pushes after its
   build. Fastest path from a change to the computers; every merge is live, so `main`
   has to stay working. The owner asked for it to run on GitHub.
2. Publish only through `release.yml`. Safest, but every update needs a version number,
   a changelog entry and a manual start.
3. Nightly publication. Fewer versions, but a change waits up to a day.

## Decisions

- On a push to `main`, a new workflow job does what `release.yml`'s `build` job does, for
  both variants, but without the installer: checks the NVIDIA modules, builds the image,
  signs it with `image/publish.sh` as `:main-<short commit>`. A last job copies both to
  `:latest` with `--preserve-digests`, only when both succeeded. Pull requests keep the
  build-only check. **[call]**
- `release.yml` stays for numbered versions and installers, and still moves `latest`.
- The key secrets live in the GitHub environment `release`. If that environment has a
  required reviewer, every merge waits for an approval; `docs/release.md` says so.
  **[call]**
- `--check` compares the booted image with the registry through the privileged helper
  (`bootc upgrade --check`) or without it, whichever needs no password. **[left to the
  builder]**
- The install guide says: install only from an installer built after the key was
  committed. **[call]**

## Left to the builder

- The exact job layout and sharing steps between `image.yml` and `release.yml`.
- The wording of `veylctl update --check`.
- Tests: one fast test for `--check`, following the existing tests of `veylctl`.

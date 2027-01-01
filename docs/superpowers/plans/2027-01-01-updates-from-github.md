# Updates from GitHub Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every merge to `main` publishes a signed `latest` image that installed systems get with `veylctl update`; `veylctl update --check` says whether one is waiting.

**Architecture:** A new workflow `publish.yml` builds both variants on a push to `main`, signs each with `image/publish.sh` as `:main-<short sha>`, and copies both to `:latest` only when both succeeded. `image.yml` keeps the build-only check for pull requests. `--check` runs the existing privileged helper with a new word `check` (`bootc upgrade --check`), allowed without a password for the local active user.

**Tech Stack:** GitHub Actions, skopeo, bootc, polkit, Rust (clap) in `crates/veylctl`.

**Spec:** `docs/superpowers/specs/2027-01-01-updates-from-github-design.md`

## Global Constraints

- One channel: `ghcr.io/elmarnazarov/<veyl-os|veyl-os-nvidia>:latest`. Installed systems already follow it (`image/build.sh`, `target=`).
- `latest` moves only after both variants are built and signed; copy with `skopeo copy --preserve-digests` so the signature stays valid.
- The private key appears only as the secrets `VEYL_SIGNING_KEY` and `VEYL_SIGNING_PASSWORD` of the environment `release`; never in the repository or a log.
- No automatic updates in the background. No ISO on each merge.
- Keep tests few and fast.

## Review Focus

- The public key `image/files/usr/share/veyl/keys/veyl-os.pub` is not committed yet: `publish.yml` must end green with a notice and publish nothing, not fail on every merge.
- One variant fails (e.g. NVIDIA modules behind the kernel): `latest` of neither variant moves.
- Two merges in quick succession: an older run must not overwrite `latest` after a newer one (`concurrency` with `cancel-in-progress: false` on one group, so runs finish in order).
- `--check` with no network or a refused authorization: a clear message and a non-zero code, never "up to date".
- `--check` combined with `--yes`: `--check` changes nothing in any case.

---

### Task 1: `veylctl update --check`

**Files:**
- Modify: `image/files/usr/libexec/veyl/system-image` (new word `check`: `exec bootc upgrade --check`; usage lines name `upgrade|rollback|check`)
- Modify: `image/files/usr/share/polkit-1/actions/org.veyl.system-image.policy` (new action `org.veyl.system-image.check`, argv1 `check`, defaults `allow_any=auth_admin`, `allow_inactive=auth_admin`, `allow_active=yes`; en+ru description "Check for a new system image" / "Проверить, есть ли новый образ системы")
- Modify: `crates/veylctl/src/main.rs` (`Update { yes, #[arg(long)] check: bool }`, doc: "Only say whether a new version is waiting.")
- Modify: `crates/veylctl/src/confirmed.rs` (`pub async fn check_update(json_output: bool) -> Result<(), Failure>`)
- Test: `crates/veylctl/tests/confirmed.rs`

**Interfaces:**
- Produces: `veylctl update --check [--json]`. Runs `pkexec /usr/libexec/veyl/system-image check` directly, without the daemon (a check is not a system change, so no journal entry). Output containing `No update available` or `No changes in` → not available; exit 0 with success → available. Text: `Veyl is up to date.` / `A new version of Veyl is waiting. Run \`veylctl update\` to get it.` JSON: `{"available": true|false}`. pkexec 126/127 → `Failure::Failed("the check was not authorized")`; other non-zero → `Failure::Failed` with the helper's stderr.

- [ ] **Step 1: Write the failing tests** in `crates/veylctl/tests/confirmed.rs`. Each puts a fake `pkexec` script first on `PATH` (in `fake.runtime.path()`) that records its arguments and prints a given text:
  - `check_says_whether_a_version_is_waiting`: fake prints `No update available.` → code 0, stdout contains `up to date`; fake prints `Update available for: docker://ghcr.io/elmarnazarov/veyl-os:latest` → code 0, `--json` stdout parses to `{"available": true}`; recorded args are `/usr/libexec/veyl/system-image check`; `fake.methods()` is empty.
  - `check_reports_a_failure`: fake exits 1 with stderr `error: network` → code non-zero, stderr contains `network`, stdout does not contain `up to date`.
- [ ] **Step 2: Run** `bash dev/run.sh cargo test -p veylctl --test confirmed` — expect the two new tests to FAIL (unknown argument `--check`).
- [ ] **Step 3: Implement** the flag, `check_update`, the helper word and the polkit action as listed above. `--check` wins over `--yes`.
- [ ] **Step 4: Run** `bash dev/run.sh cargo test -p veylctl` — all PASS; `sh -n image/files/usr/libexec/veyl/system-image` — no output; `xmllint --noout` on the policy (or `python3 -c 'import xml.dom.minidom,sys;xml.dom.minidom.parse(sys.argv[1])'`) — no error.
- [ ] **Step 5: Commit** `feat(veylctl): say whether a new version is waiting`

### Task 2: Publish on each merge to `main`

**Files:**
- Create: `.github/workflows/publish.yml`
- Modify: `.github/workflows/image.yml` (drop the `push` trigger; pull requests only — `publish.yml` builds on `main`)

**Interfaces:**
- Consumes: `image/build.sh image <variant>`, `image/publish.sh <local> <registry/name:tag>`, the NVIDIA module check steps of `release.yml` (copy them).
- Produces: tags `:main-<7-char sha>` and `:latest` for `veyl-os` and `veyl-os-nvidia`.

Layout:
- `on: push: branches: [main]`, same `paths` as `image.yml` plus `.github/workflows/publish.yml`; also `workflow_dispatch`.
- `concurrency: { group: publish, cancel-in-progress: false }`. `permissions: contents: read`.
- Job `check`: output `ready=true` only if `image/files/usr/share/veyl/keys/veyl-os.pub` exists; otherwise `echo "::notice::..."` pointing at `docs/release.md` and `ready=false`.
- Job `build` (`needs: check`, `if: needs.check.outputs.ready == 'true'`, `environment: release`, `packages: write`, `timeout-minutes: 120`), matrix as in `release.yml`: free disk space, NVIDIA module check (nvidia only), `bash image/build.sh image ${{ matrix.variant }}` with `VEYL_IMAGE=localhost/<name>:45`, then `image/publish.sh` to `$REGISTRY/<name>:main-<sha7>`.
- Job `latest` (`needs: build`, `packages: write`): `skopeo login`, then for both names `skopeo copy --preserve-digests ...:main-<sha7> ...:latest`.

- [ ] **Step 1: Write** `publish.yml` and trim `image.yml` as above.
- [ ] **Step 2: Verify** `docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:latest -color` — no findings for `publish.yml` or `image.yml`.
- [ ] **Step 3: Commit** `ci: publish a signed latest image on each merge to main`

### Task 3: Say how it works

**Files:**
- Modify: `docs/release.md`
- Modify: `docs/install.md` (part 7)
- Modify: `CHANGELOG.md` (unreleased section, if the file has one; otherwise none)

Content:
- `release.md`: a section "Updates on each merge" at the top: each merge to `main` that touches the system reaches every Veyl computer, so `main` has to work; the first publication waits for the key (the once-only steps stay as they are); in the environment `release` a required reviewer means every merge waits for an approval; packages are made public once, the repository itself may stay private (Actions minutes and package storage are free only for public ones — say so in one line); the manual `release` workflow still makes numbered versions and installers.
- `install.md` part 7: `veylctl update --check`; install only from an installer made after the key was added, since an earlier one can never update.

- [ ] **Step 1: Write** the changes.
- [ ] **Step 2: Commit** `docs: updates on each merge to main`

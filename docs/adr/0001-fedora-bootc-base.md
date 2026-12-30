# ADR 0001: Fedora bootc as the base

Date: 2026-12-31. Status: accepted, replaces the Arch choice of the vision document.

**Context.** The audience includes people without Linux experience, and agents
change the system. A failed update must be recoverable without a terminal.

**Decision.** Build Veyl as a Fedora bootc 45 image.

**Alternatives.** Arch: fresher and simpler to package, but image updates and
rollback would be ours to build. NixOS: strong rollback, hard for newcomers.
Debian: graphics stack ages quickly.

**Consequences.** System changes need an image rebuild. Programs come from
Flatpak. Code must not call dnf or pacman, so the base stays replaceable.

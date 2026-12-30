# ADR 0002: niri first, own compositor later

Date: 2026-12-31. Status: accepted.

**Context.** An own Smithay compositor is the largest risk in the vision and does
not prove the main idea: agents that do real work on the desktop.

**Decision.** M1 uses niri from Fedora. The shell talks to it through one adapter.

**Consequences.** Some glass effects may be limited. Replacing niri later touches
the adapter and the session files, not the rest of the shell.

# Refresh

macbar reads the local signals every 15 minutes and `mac updates` every 30 minutes by default; `--settings` can set 5, 15 or 30 for local signals and 15, 30 or 60 for GitHub. Wake, a new `/run/current-system` and a moved HEAD still check the local signals at once. Opening the menu never waits; its checked line says how long ago the local signals were read, or "Checking…" while a read runs.

## Sub-features

- refresh.check-now: Check now reads everything at once.
- refresh.checked: "Checked just now", "Checked N min ago" or "Checking…".
- refresh.triggers: wake, a new system and a moved HEAD read the local signals.

## How to get to it (user POV)

- Open the menu: the checked line is above Check now.

## Driving it with verify:macbar

Preconditions: baseline.

- `launch --scenario live`, wait two minutes, `open-menu`, `screenshot`; the line reads "Checked 2 min ago".
- Pick Check now; the log at `~/Library/Caches/macbar-verify/log` gains a state line once the reads finish, and the reopened menu reads "Checked just now".

## Gotchas

- The schedule itself, including wake detection, is unit-tested in `tests/schedule.rs`; a live wake proof needs the Mac to sleep.
- Fixture scenarios answer instantly, so "Checking…" is only visible with `live`.

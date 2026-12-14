# Menu signals

Clicking the item opens a native menu that lists, top to bottom: the state, commits not applied from HEAD and from main, the update PRs, doctor findings with their details in submenus, disk, `/nix`, `flake.lock` age, uncommitted files and agent versions, then the actions and the checked line.

## Sub-features

- menu.summary: the first line names the state; the item's tooltip adds its reasons.
- menu.not-applied: commits on HEAD and on main that the running system lacks.
- menu.prs: each open update PR with its checks.
- menu.doctor: one submenu per finding, its detail wrapped across lines.
- menu.machine: disk, `/nix`, `flake.lock` age, uncommitted files, Agent versions submenu.

## How to get to it (user POV)

- Click the macbar item in the menu bar.

## Driving it with verify:macbar

Preconditions: baseline.

- Something to do: `launch --scenario todo`, `open-menu`, `screenshot --out <dir>/menu-todo.png`; the first line reads "Something to do", HEAD and main lack 2 and 4 commits, the checkout is 1 commit behind GitHub, and PRs #89 (passing) and #90 (pending) are listed. `doctor`'s `state` has the full summary. A warning `session` row (a setting that waits for a login) reads "log out to finish" in the summary rather than counting as a doctor warning; `tests/menu.rs` covers it.
- Problem: `launch --scenario problem`, `open-menu`, `open-submenu "warn taps"`, `screenshot`; "Doctor: 2 findings" with `fail nix-daemon` first and the taps detail wrapped over four lines, and "Disk: 12 GiB free".
- Can't tell: `launch --scenario unknown`, `open-menu`, `screenshot`; "Update PRs: can't tell", whose submenu reads "exit 2: mac updates: gh is not signed in". No line is wider than `menu::WIDTH` characters: a longer one is cut, and its submenu holds the full text.
- Close with `close-menu`, then `stop`.

## Gotchas

- A submenu opens only on hover or a click on its row; `open-submenu` clicks it, and a capture with it open is scaled down to fit the menu's window.
- The real `mac` (`--scenario live`) can take minutes for doctor and updates.

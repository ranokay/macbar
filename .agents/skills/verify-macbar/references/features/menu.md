# Menu signals

Clicking the item opens a native menu that lists, top to bottom: a two-line header with the state and its headline, Apply, Pull and apply (only while the checkout is behind) and Show diff, the Checkout section (commits not applied from HEAD and from main, Behind GitHub, Uncommitted), the Update PRs section with each PR's checks, the Doctor section with findings whose details wrap in submenus, the Machine section (disk, `/nix`, `flake.lock` age, Agents with versions in a submenu), Open Map, the checked line, Check now, Settings… (⌘,), About macbar and Quit macbar.

## Sub-features

- menu.summary: the first line names the state; the item's tooltip adds its reasons.
- menu.not-applied: commits on HEAD and on main that the running system lacks.
- menu.prs: each open update PR with its checks.
- menu.doctor: one submenu per finding, its detail wrapped across lines.
- menu.machine: disk, `/nix`, `flake.lock` age, Agents submenu, with uncommitted files under Checkout.

## How to get to it (user POV)

- Click the macbar item in the menu bar.

## Driving it with verify:macbar

Preconditions: baseline.

- Something to do: `launch --scenario todo`, `open-menu`, `screenshot --out <dir>/menu-todo.png`; the header reads "Something to do" with its summary line, Checkout shows 2 commits from HEAD, 4 from main, 1 behind GitHub and 1 file uncommitted, Pull and apply… appears, Update PRs lists #89 (passing) and #90 (pending), and the Doctor section reads "Doctor · 2 ok, 1 warning". `doctor`'s `state` has the full summary. A warning `session` row (a setting that waits for a login) reads "log out to finish" in the summary rather than counting as a doctor warning; `tests/menu.rs` covers it.
- Problem: `launch --scenario problem`, `open-menu`, `open-submenu "taps"`, `screenshot`; "Doctor · 1 ok, 1 warning, 1 failure" with `nix-daemon: the Nix daemon is not running` first and the taps detail wrapped over four lines in its submenu, and Disk free 12 GiB.
- Can't tell: `launch --scenario unknown`, `open-menu`, `screenshot`; Update PRs has a "Can't tell" row whose submenu reads "exit 2: mac updates: gh is not signed in". No label or note is wider than `menu::WIDTH` characters (header subtitles use `menu::SUBTITLE_WIDTH`): a longer one is cut. Doctor findings and failed readings keep their full text, wrapped, in their submenu; other cut labels and values, such as a long agent version, do not.
- Close with `close-menu`, then `stop`.

## Gotchas

- A submenu opens only on hover or a click on its row; `open-submenu` clicks it, and a capture with it open is scaled down to fit the menu's window.
- The real `mac` (`--scenario live`) can take minutes for doctor and updates.

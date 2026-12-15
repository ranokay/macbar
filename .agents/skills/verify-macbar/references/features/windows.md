# Settings and About windows

Settings… opens a read-only Rune window with three tabs. General shows the check intervals, menu bar icon style, the declaring file with Edit… (which opens `<checkout>/<declared_in>` in the configured editor) and the checkout. Notifications shows the four notification toggles, what a click opens and quiet hours (or Off). Actions shows the terminal name, the editor and, for each of the four actions, the `mac` command with how it starts (`opens <url or path>` or `runs <program> <args>`). About macbar opens the About window: app icon, version, Rune revision, `mac … --json`, checkout, running generation, and Release notes, ADR 0020 and Log links (Log opens the `--log` file when given). Both use the Map's light or dark theme and Dock icon behaviour.

## Sub-features

- windows.settings: every tab shows the effective values from `--settings`, or the defaults without it; every control is read-only; Edit… opens the declaring file in the configured editor (VS Code or Zed arguments).
- windows.about: version, Rune revision embedded from `Cargo.lock`, checkout shown with `~`, generation and short revision from `mac status`, and the three links.
- windows.menu: Settings… (⌘,) and About macbar sit above Quit macbar with their symbols forced visible.

## How to get to it (user POV)

- Open the menu and pick Settings… or About macbar.

## Driving it with verify:macbar

Preconditions: none; headless renders open nothing on the desktop.

- `windows --out DIR` renders `settings-general`, `settings-notifications`, `settings-actions` and `about` over `tests/fixtures/settings.json` (or `--settings PATH`) and the map status fixture, light and dark through Rune's `--snap`.
- The fixture settings exercise `open` and `run` actions, quiet hours and the optional log link; `tests/windows.rs` proves tab switching, Edit…, link targets and errors on a headless runtime.

## Gotchas

- The headless renders do not paint the macOS traffic lights; the real window does.
- The menu rows and tab clicks are covered by `tests/menu.rs` and `tests/windows.rs`; opening the real window from the menu is a desktop capture.

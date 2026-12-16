# Map window

Open Map… opens a Rune window, with a Dock icon while it is open: a sidebar of five sections (Status, Apps and tools, macOS settings, Agents and MCP, Services) with counts, a bar of apps and agents per source, a grouped list, a detail pane, and one search across every section. It follows the system's light or dark mode. It reads `mac inventory --json` each time it opens, and the refresh thread's `mac status` and `mac doctor`.

## Sub-features

- map.sections: each section groups its items (apps by source, settings by area, agents then MCP servers, declared services then allowed ones). The apps doctor's `apps` row names as undeclared lead Apps under "Not declared", and the login items its `login` row reports lead Services under "Starts at login or in the background"; both come from the rows' `items`.
- map.search: a query lists matches from every section under "Section › group"; picking a section ends it.
- map.detail: value or version, source, why, description, facts, the doctor finding that names the item, and where it is declared.
- map.findings: a dot on each item a doctor row names (a missing cask, App Store app or drifted default) and on the section.
- map.open: Open in VS Code (or Zed, as Settings chooses) runs the `run` the settings declare for it, by default through `/usr/bin/open`, with `<checkout>/<file>:<line>`: the line is searched for in the file when the inventory has none, and left out when none is found. When the editor does not start, or exits non-zero, the reason shows under the button until another item is selected.
- map.dock: the Dock icon shows while the window is open; ⌘Q and the Dock's Quit close the window and leave macbar in the menu bar.

## How to get to it (user POV)

- Open the menu and pick Open Map….

## Driving it with verify:macbar

Preconditions: none; nothing opens on the desktop.

- `map --out "$(~/.agents/skills/evidence/scripts/evidence path)"` renders every scene of `examples/map.rs` over `tests/fixtures/map/`, light and dark, headless through Rune's `--snap`. `--scene NAME` and `--theme light|dark` narrow it; both repeat. The scenes are whatever `cargo run --example map -- --list-scenes` prints.
- Scenes: `status` (doctor rows, the defaults finding selected), `apps` (the missing Zed cask), `settings` (the drifted Dock tile size), `agents`, `services` (an allowed exception and its reason), `undeclared` and `login` (the fixture's rows plus `doctor-extra.json`: an undeclared app, and a login item whose app is gone), `search` ("dock" across sections), `loading` (before the inventory answers).
- Pick at most five renders that show the change for the PR; open each one before attaching it.

## Gotchas

- The renders prove layout and content; `tests/map.rs` proves the clicks (section, item, Open in VS Code and a missing `code`) on a headless runtime. Opening the real window from the real menu is a desktop capture of the user's screen; do it only when ranokay asks, and never attach it if it shows their other windows.
- `launch --scenario map` answers `mac inventory` too, but its checkout is this repository, so lines that the inventory leaves out are not found and Open in VS Code opens files that do not exist there.

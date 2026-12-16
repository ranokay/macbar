---
name: verify-macbar
description: Verify macbar, the menu bar item and Map window for one Mac's nix-darwin configuration, by starting it against a fixture scenario or the real `mac`, opening its real native menu through cua-driver and capturing it, or rendering the Map headless. Use when a change touches what the icon, the menu or the Map shows, the refresh, the actions or the notification.
---

# verify-macbar

macbar has a status item in the macOS menu bar whose native menu macOS draws, and Rune windows: the Map, Settings and About. The windows are proven headless (see Map and Settings below). Rune does not draw the menu, so its contents are proven two ways: `cargo test` builds the menu model from `tests/fixtures/`, and this skill opens the real menu and captures it. Everything goes through `mise run verify:macbar -- <command>`, which prints one JSON object on stdout.

The menu bar is on the user's real desktop. Drive only the macbar this skill started: its state lives in `~/Library/Caches/macbar-verify/` (override with `MACBAR_VERIFY_STATE`), and it finds its own item by the position macbar logs (`macbar: menu bar item at X,Y size WxH`, physical pixels from the top left, the space of cua-driver's full-size desktop capture).

## Launch

```sh
mise run verify:macbar -- launch --scenario todo            # debug build, fixture answers
mise run verify:macbar -- launch --scenario problem --bundle # Macbar.app, for the notification
mise run verify:macbar -- launch --scenario live             # the real `mac` and ~/dotfiles
mise run verify:macbar -- launch --scenario todo --settings FILE # other terminals and editors
```

Scenarios `clear`, `todo`, `problem`, `unknown` and `map` answer `mac status|doctor|updates|inventory --json` from `tests/fixtures/<scenario>/` through `scripts/fake-mac` (a scenario without an inventory answers with `map`'s); `live` runs the real `mac` with `~/dotfiles` as the checkout (`mac doctor` and `mac updates` take seconds to minutes). A fixture scenario gets its own checkout, `~/Library/Caches/macbar-verify/checkout`, whose `modules/home/macbar.json` starts as `tests/settings/preferences.json` at every launch: the Settings window edits it, and an edit to the file shows within 5 seconds. `live` edits the real one in `~/dotfiles`. `--settings FILE` passes other declared settings (see `docs/settings.md`), and the preferences then start with the first terminal and editor it declares; without it macbar uses its defaults. Launch is ready when it prints the doctor JSON: macbar has read every signal and logged its position. A second launch refuses while the first runs.

## Doctor

```sh
mise run verify:macbar -- doctor
```

Read-only. It reports the pid, scenario, binary, current state line, menu bar position and cua-driver's Accessibility and Screen Recording permissions. `ok: false` names the command to run first. If the position is negative or under the camera housing, the item is hidden: a menu bar manager keeps it in its hidden section, or the bar is full. Ask the user to show it (Command-drag it right of the notch, or pin it in their manager); never rearrange their menu bar yourself.

## Drive

```sh
mise run verify:macbar -- open-menu
mise run verify:macbar -- screenshot --out "$(~/.agents/skills/evidence/scripts/evidence path)/menu-todo.png"
mise run verify:macbar -- open-submenu "Agents"
mise run verify:macbar -- screenshot --out "$(~/.agents/skills/evidence/scripts/evidence path)/menu-agents.png"
mise run verify:macbar -- close-menu
```

`open-menu` clicks the centre of the item through `cua-driver call click` with `scope: desktop`, waits a second, and leaves the menu open. With a menu open, `screenshot` captures the menu's own window, so nothing behind it shows, and cuts it to the menu; with none open, it crops the menu bar around the item, which is the icon's proof. `open-submenu LABEL` reads the open menu's text with Vision through `scripts/menu-image.swift`, since the menu has no accessibility tree cua-driver can reach, and clicks the row containing LABEL. A submenu is a child window of the menu, so a capture with one open shows both, scaled down to fit the menu's window, and `open-submenu` refuses while a submenu is already open. `close-menu` clicks the item again: Escape cannot reach a menu that has no window for cua-driver to target. Per feature, follow [references/features/README.md](references/features/README.md).

## Map

```sh
mise run verify:macbar -- map --out "$(~/.agents/skills/evidence/scripts/evidence path)"
mise run verify:macbar -- map --out DIR --scene settings --theme dark
```

Renders the Map window headless from `tests/fixtures/map/` through `examples/map.rs` and Rune's `--snap`, one PNG per scene and theme (`map-<scene>-<theme>.png`). Nothing opens on the desktop, so a render never shows the user's windows. The scenes and what each proves are in [references/features/map.md](references/features/map.md).

## Settings

```sh
mise run verify:macbar -- settings --out DIR
mise run verify:macbar -- settings --out DIR --scene problem --theme dark
```

Renders the Settings window headless from `tests/settings/` through `examples/settings.rs`, one PNG per scene and theme (`settings-<scene>-<theme>.png`), each as tall as its content: `general`, `notifications`, `notifications-off` (macOS hides macbar's notifications), `problem` (a file macbar cannot read) and `error` (a refused save). About is the system's panel, which only a running macbar opens; capturing it is in [references/features/windows.md](references/features/windows.md).

## Evidence

The proof of a menu change is the screenshot of the real menu in the scenario that shows it, plus `doctor`'s JSON and the log at `~/Library/Caches/macbar-verify/log`. The proof of a Map change is the `map` renders of the scenes it changes, light and dark; a Settings change is the `settings` renders, light and dark, and an About change a capture of the panel that the launched bundle opens, taken by its window ID as [references/features/windows.md](references/features/windows.md) says. For a coloured icon, set `icon` to `"colour"` in the launched macbar's preferences file. Save screenshots under the evidence directory (`evidence path`), never in the repository. Open each one before attaching it: it must show the menu, the menu bar or macbar's own window only, and no window content of the user's. A notification proof is the log's `notified:` line; see [references/features/notification.md](references/features/notification.md).

## Cleanup

```sh
mise run verify:macbar -- close-menu   # when a menu is still open
mise run verify:macbar -- stop
```

`stop` kills only the pid this skill started and keeps the log. A `--bundle` launch leaves `~/Library/Caches/macbar-verify/bundle/`; remove it when the run is done. The screenshots stay in the evidence directory.

## Helpers

- `scripts/verify` is the CLI behind `mise run verify:macbar`; `mise run verify:macbar -- commands` lists its commands, and every destructive one takes `--dry-run`, which checks the same arguments as the real run and does nothing else, except that only a real `map` or `settings` run checks scene names, since listing them needs a build.
- `scripts/menu-image.swift find IMAGE LABEL | trim IMAGE OUT` finds a row's text in a capture and cuts a capture to its opaque pixels. It runs with `swift`, from the Xcode command line tools that cargo already links with; its first Vision call in a session takes about 30 seconds.
- `scripts/fake-mac <status|doctor|updates|inventory> --json` answers from `$MACBAR_SCENARIO`, with the exit code in `<subcommand>.exit` and stderr in `<subcommand>.stderr`. To try a new state, add a scenario directory under `tests/fixtures/` and a test in `tests/menu.rs` for it.

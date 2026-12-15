# Actions

The menu's actions: each update PR opens in the browser; Apply… or Apply N commits…, Pull and apply… (whose Warp tab runs `mac apply --pull`), Show diff… and Run doctor… start as `--settings` declares — by default `warp://tab_config/mac_<action>?new_window=true` through `/usr/bin/open`, or an `open` target or direct `run` argv — and Pull and apply… appears only while the checkout is behind GitHub; Open Map… opens the Map window ([map.md](map.md)); Settings… and About macbar open their windows ([windows.md](windows.md)); Check now refreshes; Quit macbar ends macbar.

## Sub-features

- actions.pr: picking an update PR opens its URL with `open`.
- actions.terminal: Apply…, Pull and apply…, Show diff… and Run doctor… start as the settings declare; when starting fails, a notification names the `mac` command.
- actions.map: Open Map… opens the Map window with a Dock icon.
- actions.quit: Quit macbar ends the process and removes the item.

## How to get to it (user POV)

- Open the menu and pick the item.

## Driving it with verify:macbar

Preconditions: baseline; for actions.terminal, the dotfiles configuration declares the `mac_*` Tab Configs (dotfiles #84).

- PR: `launch --scenario todo`, `open-menu`, then click the "#89 …" row with `cua-driver call click` in desktop scope at the row's position in the crop; the browser opens https://github.com/ranokay/dotfiles/pull/89.
- Run doctor…: pick it the same way; Warp opens a new window running `mac doctor`.
- Open Map…: the window is verified headless; see [map.md](map.md).
- Quit: pick Quit macbar; `doctor` then reports no running macbar and the item is gone from a fresh capture.

## Gotchas

- Never pick Apply… or Pull and apply… during verification: they activate a system.
- Before dotfiles #84 declares the Tab Configs, Warp opens without running anything.
- The URLs themselves are unit-tested in `tests/menu.rs`; drive them only to prove the hand-off.

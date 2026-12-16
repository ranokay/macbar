# macbar verification map

This directory is the maintained source for verifying what macbar's menu bar item and Map window show and do. Read the index, then use the matching feature file as the recipe.

## Baseline preconditions

- cua-driver has Accessibility and Screen Recording (`mise run verify:macbar -- doctor` reports both).
- No macbar from an earlier run is running: `mise run verify:macbar -- stop`.
- The item is visible in the menu bar; `doctor`'s position is on screen and right of the notch.
- Never drive a macbar this skill did not start, such as the one the dotfiles launchd agent runs.

## Driving conventions

- Start each recipe with its own `launch --scenario`; the fixtures make the state deterministic.
- Use `live` only for a proof against the real `mac` and say so with the evidence.
- Never pick Apply…: it opens a terminal that runs `mac apply`, which activates a system.

## Proof and skip reporting

- Capture the menu open, cropped to the menu and the menu bar.
- Record the scenario and the feature ID with every screenshot.
- Report a feature whose entry point is unreachable (hidden item, missing permission) with the command and the unmet precondition, not as verified another way.

## Features

| ID | File | What it covers |
| --- | --- | --- |
| icon | [icon.md](icon.md) | The four icon states |
| menu | [menu.md](menu.md) | The signals the menu lists |
| actions | [actions.md](actions.md) | Update PR links, terminal actions, Open Map…, Quit macbar |
| map | [map.md](map.md) | The Map window, rendered headless |
| windows | [windows.md](windows.md) | The native Settings window and About panel, drawn without showing them |
| refresh | [refresh.md](refresh.md) | Check now and the checked line |
| notification | [notification.md](notification.md) | The problem notification |

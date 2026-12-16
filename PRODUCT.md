# macbar

A menu bar status item and a visual map of one Mac's nix-darwin configuration ([ranokay/dotfiles](https://github.com/ranokay/dotfiles)), for its owner.

## Who it's for

- ranokay, on the one Mac the dotfiles configure. It is not a template for other machines.

## Goals

- Show at a glance whether the Mac matches `main` and whether anything needs attention: a doctor finding, low disk, commits not applied, a green update PR.
- Make the configuration visible without reading Nix files: every app and tool by source, every macOS setting and why it is set, the agents and MCP servers, the background services, and the file that declares each.
- Read the settings the dotfiles declare (`--settings`) and the preferences file they name: check intervals, which doctor and update transitions notify, quiet hours, what a notification click opens, how the four terminal actions start (an `open` target or a direct `run` argv), which terminal and editor the windows use, and the menu bar icon style. The Settings window edits the preferences file and opens it in the chosen editor; About shows the version, Rune revision, checkout, running generation and links.
- Validate both settings files with `--check-settings <path> --checkout <checkout>`, so the dotfiles gate can check what it generates.

## Non-goals

- Changing the Mac or its configuration. macbar reads `mac … --json` and the declared settings only; besides the preferences file in the dotfiles checkout ([dotfiles ADR 0022](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0022-macbar-preferences.md)) it writes nothing. Applying goes through the `mac` CLI, and the declared settings are edited in the dotfiles ([dotfiles ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md)).
- Being a second source of truth: the preferences file belongs to the dotfiles; macbar writes it in the layout `docs/settings.md` documents and never commits it. Nothing macbar shows is stored anywhere else.
- Other Macs, other users, or other operating systems.

## Quality bars

- **Platforms:** macOS on Apple Silicon, shipped as an ad-hoc-signed `Macbar.app` that dotfiles pins and runs from the Nix store.
- **Performance:** opening the menu never waits on a command; refreshes run in the background.
- **Privacy:** everything stays on the Mac, except `mac updates`, which asks GitHub about the dotfiles repository through `gh`.

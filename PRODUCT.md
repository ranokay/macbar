# macbar

A menu bar status item and a visual map of one Mac's nix-darwin configuration ([ranokay/dotfiles](https://github.com/ranokay/dotfiles)), for its owner.

## Who it's for

- ranokay, on the one Mac the dotfiles configure. It is not a template for other machines.

## Goals

- Show at a glance whether the Mac matches `main` and whether anything needs attention: a doctor finding, low disk, commits not applied, a green update PR.
- Make the configuration visible without reading Nix files: every app and tool by source, every macOS setting and why it is set, the agents and MCP servers, the background services, and the file that declares each.
- Read the settings the dotfiles declare (`--settings`): check intervals, which doctor and update transitions notify, quiet hours, what a notification click opens, how the four terminal actions start (an `open` target or a direct `run` argv), which editor opens declaring files, and the menu bar icon style. The Settings window shows them read-only and opens the declaring file; About shows the version, Rune revision, checkout, running generation and links.
- Validate that settings file on its own with `--check-settings`, so the dotfiles gate can check what it generates.

## Non-goals

- Changing the Mac or its configuration. macbar reads `mac … --json` and the settings file only; it never writes settings, applying goes through the `mac` CLI (normally in a terminal, or a declared `run` action), and editing goes through the declaring file ([dotfiles ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md)).
- Being a second source of truth: nothing macbar shows is stored or edited here; the settings file's format is documented in `docs/settings.md`.
- Other Macs, other users, or other operating systems.

## Quality bars

- **Platforms:** macOS on Apple Silicon, shipped as an ad-hoc-signed `Macbar.app` that dotfiles pins and runs from the Nix store.
- **Performance:** opening the menu never waits on a command; refreshes run in the background.
- **Privacy:** everything stays on the Mac, except `mac updates`, which asks GitHub about the dotfiles repository through `gh`.

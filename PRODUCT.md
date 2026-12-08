# macbar

A menu bar status item and a visual map of one Mac's nix-darwin configuration ([ranokay/dotfiles](https://github.com/ranokay/dotfiles)), for its owner.

## Who it's for

- ranokay, on the one Mac the dotfiles configure. It is not a template for other machines.

## Goals

- Show at a glance whether the Mac matches `main` and whether anything needs attention: a doctor finding, low disk, commits not applied, a green update PR.
- Make the configuration visible without reading Nix files: every app and tool by source, every macOS setting and why it is set, the agents and MCP servers, the background services, and the file that declares each.

## Non-goals

- Changing the Mac or its configuration. macbar reads `mac … --json` only; applying goes through the `mac` CLI in a terminal, and editing goes through the declaring file ([dotfiles ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md)).
- Being a second source of truth: nothing macbar shows is stored or edited here.
- Other Macs, other users, or other operating systems.

## Quality bars

- **Platforms:** macOS on Apple Silicon, shipped as an ad-hoc-signed `Macbar.app` that dotfiles pins and runs from the Nix store.
- **Performance:** opening the menu never waits on a command; refreshes run in the background.
- **Privacy:** everything stays on the Mac, except `mac updates`, which asks GitHub about the dotfiles repository through `gh`.

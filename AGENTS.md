# macbar

A Rune menu bar app and map that reads one Mac's `mac … --json` output; see `PRODUCT.md`.

Profiles: universal, swift, apple

## Commands

- `mise run check`: every Gate
- `mise run assets`: every brand export from `assets/brand`; add `--check` to verify
- `mise run dev`: runs macbar from the checkout against the real `mac` and `~/dotfiles`
- `mise run build`: builds the release binary in `target/release/macbar`
- `mise run bundle`: builds `target/bundle/Macbar.app`, signed ad hoc; notifications work only from the bundle
- `mise run release -- vX.Y.Z`: builds `Macbar.app.zip` the way a release publishes it; it refuses a tag other than `v` and `Cargo.toml`'s version
- `mise run verify:macbar -- <command>`: opens and captures the real menu, or renders the Map and the Settings/About pages headless (`map --out DIR`, `windows --out DIR`); see `.agents/skills/verify-macbar/SKILL.md`
- `cargo run --example map -- --snap OUT.png --scene apps --theme dark --size 1100x700 --settle`: one headless render of the Map window over `tests/fixtures/map/`
- `cargo run --example windows -- --snap OUT.png --scene settings-general --theme dark --settle`: one headless render of a Settings tab or About over `tests/fixtures/settings.json` (each scene uses its page size; `--settings PATH` overrides the fixture)
- `scripts/bump-rune [rev]`: moves the Rune pin to `dev`'s head (or `rev`), rebuilds the patch list from Rune's, follows Rune's Rust release and runs `cargo update`; needs `rustup`
- `scripts/refresh-schemas [ref]`: downloads the `mac --json` schemas from `ranokay/dotfiles` at `ref` (default `main`) into `tests/schemas/` and records the commit in `tests/schemas/SOURCE`

## Constraints

- Releases: merging a PR that moves `Cargo.toml`'s version (and `Cargo.lock`'s) releases it. On that push to `main`, `.github/workflows/release.yml` finds the version untagged, runs the Gates on macOS, then `mise run release`, and publishes `Macbar.app.zip` to a GitHub release with generated notes, after checking GitHub's digest of it; GitHub creates the `vX.Y.Z` tag at the merge commit when the release goes public. A push that leaves the version alone releases nothing, and one that moves it below the latest tag fails. A `v*` tag pushed by hand releases the same way.
- macbar only reads `mac … --json` and never writes the Mac's state or configuration, unless a dotfiles ADR superseding [ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md) changes that. Its settings are declared in the dotfiles and passed as `--settings <path>`; `docs/settings.md` owns the format, allowed values and defaults, and `--check-settings <path>` validates a file without running macbar.
- Rune is pinned to one `dev` revision. The `rune` dependency and every `[patch.crates-io]` line in `Cargo.toml` move together, at the same rev and URL, and the Rust release in `mise.toml` and `rust-version` follow Rune's `rust-toolchain.toml`. `.github/workflows/update-rune.yml` runs `scripts/bump-rune` each Monday and keeps one rolling PR open through the update GitHub App (`UPDATE_APP_CLIENT_ID` variable, `UPDATE_APP_PRIVATE_KEY` secret); the Gates on that PR decide whether it merges.
- No workaround of an official way: use the crate's own API, Cargo's own mechanism or Apple's documented path. Only an upstream defect, a missing way, or a requirement of macbar that rules the official way out justifies another, and each one is an entry in `docs/workarounds.md` that the code cites; `tests/workarounds.rs` holds the two together.
- No Factory Profile covers Rust yet: the cargo steps live in this repository's `hk.pkl`, and the Gate jobs run on a macOS runner because Rune's macOS backend does not build on Linux.

## Profiles

The `Profiles:` line and the includes must agree. The Factory's `profiles` Gate checks the Factory's own packages; keep a consuming repo's line and includes aligned the same way. To add a Language or Platform Profile, add its pinned mise and task includes and amend its hk file. A web app, for example:

```md
Profiles: universal, typescript, web
```

```toml
include = [
  "git::https://github.com/ranokay/factory.git//profiles/universal/mise.toml?ref=vX.Y.Z",
  "git::https://github.com/ranokay/factory.git//profiles/typescript/mise.toml?ref=vX.Y.Z",
  "git::https://github.com/ranokay/factory.git//profiles/web/mise.toml?ref=vX.Y.Z",
]

[settings]
experimental = true

[task_config]
includes = [
  "git::https://github.com/ranokay/factory.git//profiles/universal/tasks.toml?ref=vX.Y.Z",
  "git::https://github.com/ranokay/factory.git//profiles/typescript/tasks.toml?ref=vX.Y.Z",
  "git::https://github.com/ranokay/factory.git//profiles/web/tasks.toml?ref=vX.Y.Z",
]
```

Mise refuses `settings` in a config include and gates remote `git::` task includes behind the experimental flag, so the root `mise.toml` sets it; a Profile fragment cannot carry it.

```pkl
amends "https://raw.githubusercontent.com/ranokay/factory/vX.Y.Z/profiles/web/hk.pkl"
```

Replace `vX.Y.Z` with the Factory release that carries the Profiles you declare. The `v0.7.0` pins in `mise.toml` and `hk.pkl` provide the tasks and Gates the Template callers run: re-pin both files whenever you add a Profile from a newer release. The workflows pin the Factory's actions by commit, like every other action.

Terms are in `GLOSSARY.md`; decisions are in `docs/adr/`.

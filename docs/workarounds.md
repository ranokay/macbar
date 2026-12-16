# Workarounds

Every place where macbar does something other than the official way: a
crate's own API, Cargo's own mechanism or Apple's documented path. Nothing
else may replace an official way, except where a requirement of macbar rules
that way out. The code comment cites the entry's ID. `tests/workarounds.rs`
fails when a cited ID is missing here, an ID here is cited nowhere, or an
entry lacks a field below.

Each entry says:

- **Kind:** `defect` (upstream does the wrong thing for macbar), `gap`
  (upstream has no way to do it), or `requirement` (an official way exists,
  and a requirement here rules it out).
- **Check:** how a removed reason is noticed. `script <path>` is a script
  that fails once the copy and upstream differ, and `review` means only a
  person can tell, by reading upstream again.
- **Reviewed:** the last date someone confirmed the reason still holds and no
  official way replaces it.

When a reason goes away, delete the code and the entry in the same change.

## WA-001: Rune's patch list is copied into Cargo.toml

- **Kind:** gap
- **Upstream:** Cargo applies only the root manifest's `[patch]` table
  ([the Cargo Book](https://doc.rust-lang.org/cargo/reference/overriding-dependencies.html#the-patch-section)),
  so Rune's own patches do not reach an app that depends on it. Rune's
  `Cargo.toml` says apps that build it patch the same crates.
- **Here:** `Cargo.toml` repeats Rune's `[patch.crates-io]` at the pinned rev,
  and `scripts/bump-rune` rebuilds it from Rune's list.
- **Remove when:** Cargo applies a dependency's patches, or Rune no longer
  patches crates.
- **Check:** script scripts/bump-rune
- **Reviewed:** 2026-12-15

## WA-002: one process starts at a time

- **Kind:** defect
- **Upstream:** on Apple platforms std has no `pipe2`, so it creates a pipe
  and then marks it close-on-exec
  ([`library/std/src/sys/pipe/unix.rs`](https://github.com/rust-lang/rust/blob/302d110fc42b0fea59a6282c00584462f2d7d541/library/std/src/sys/pipe/unix.rs#L8-L40)).
  A process another thread starts in between inherits the pipe.
- **Here:** `mac::spawn` holds one lock around every spawn, so `mac status`
  never waits on `mac doctor`'s output. `tests/spawn.rs` fails most runs
  without it.
- **Remove when:** std creates pipes close-on-exec atomically on Apple
  platforms, or spawns with `POSIX_SPAWN_CLOEXEC_DEFAULT`.
- **Check:** review
- **Reviewed:** 2026-12-15

## WA-004: Macbar.app is signed ad hoc

- **Kind:** requirement
- **Upstream:** Apple's way to ship a Mac app outside the App Store is a
  Developer ID signature and notarization
  ([Apple's guide](https://developer.apple.com/developer-id/)), which needs a
  paid Apple Developer membership.
- **Here:** `scripts/bundle` signs with `codesign --sign -`. The app runs only
  on the Mac that installs it from the dotfiles pin, and macOS keeps its
  notification permission across an ad-hoc re-sign
  ([ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md)).
- **Remove when:** macbar is signed with a Developer ID.
- **Check:** review
- **Reviewed:** 2026-12-15

## WA-005: the menu uses AppKit directly

- **Kind:** gap
- **Upstream:** Rune's `TrayItem` has no image, section header, attributed title, subtitle,
  trailing badge or aligned value.
- **Here:** `src/status_item.rs` owns the `NSStatusItem` and its `NSMenu` through
  `objc2-app-kit`, while Rune still runs the app and draws the Map window.
- **Remove when:** Rune's `TrayItem` can carry an image, a section header, an attributed title,
  a subtitle, a trailing badge and an aligned value.
- **Check:** review
- **Reviewed:** 2026-12-15

## WA-006: macOS 27 menu item image visibility is set through msg_send

- **Kind:** gap
- **Upstream:** macOS 27 hides `NSMenuItem` images unless `preferredImageVisibility` is
  `.visible`, and objc2-app-kit 0.3.2 binds neither the property nor
  `NSMenuItemImageVisibility`.
- **Here:** `src/status_item.rs` sends `setPreferredImageVisibility:` after checking
  `respondsToSelector:` for every menu item image: the row symbols, tone dots and the
  header state glyph. On older macOS versions where the selector is absent, `show_image`
  leaves visibility alone.
- **Remove when:** objc2-app-kit binds `preferredImageVisibility`.
- **Check:** review
- **Reviewed:** 2026-12-15

## WA-007: build.rs reads Rune's revision from Cargo.lock

- **Kind:** gap
- **Upstream:** Cargo exposes only the crate's own metadata to a build
  script, such as `CARGO_PKG_VERSION`, and has no environment variable for a
  dependency's git revision
  ([Cargo build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html#inputs-to-the-build-script)).
- **Here:** `build.rs` parses `Cargo.lock` with the `toml` crate and reads the
  `rev=` from the `rune` package's git source, embedding it as `RUNE_REV` for
  the About window.
- **Remove when:** Cargo provides a dependency's source revision to build
  scripts, or Rune exposes its own revision at compile time.
- **Check:** review
- **Reviewed:** 2026-12-15

## WA-008: Rune's default enter/exit fade does not register the layer effects hook

- **Kind:** defect
- **Upstream:** Rune gives every element a default `Transition::opacity()` enter/exit
  fade, applied in `runtime/commit/apply.rs` and `runtime/commit/apply/exits.rs` via
  `unwrap_or_else(Transition::opacity)` without calling `register_layer_effects`.
  Switching Settings tabs swaps the keyed `pane:<tab>` forms in
  `src/window/settings.rs`, so both panes paint at opacity below 1 as `Kind::Layer`;
  `prepare.rs` and [`encode.rs`](https://github.com/anomalyco/rune/blob/3047c48a0c1fbe74e7f9b3408f3f8304f4107b24/crates/rune-render/src/layers/encode.rs#L205)
  debug-assert without `LAYER_EFFECTS_HOOK`, and release builds drop the layer plan.
  The implicit default fade misses the registration that explicit builders such as
  `El::transition` perform.
- **Here:** `src/main.rs` calls `.prewarm_effects(PrewarmEffects::ISOLATION)`, whose
  `register_for_effects` registers `LAYER_EFFECTS_HOOK`.
- **Remove when:** Rune registers `LAYER_EFFECTS_HOOK` when it applies the implicit
  default enter/exit fade on mount or unmount in `runtime/commit/apply.rs` and
  `runtime/commit/apply/exits.rs`.
- **Check:** review
- **Reviewed:** 2026-12-15

## WA-009: the Settings window is SwiftUI, linked as a static library

- **Kind:** gap
- **Upstream:** Rune draws its own controls and has no form made of the
  system's: no grouped `Form`, `Toggle`, `Picker` or `DatePicker`, and no
  toolbar of settings panes. SwiftUI and AppKit are Apple's way to make one
  ([Settings](https://developer.apple.com/design/human-interface-guidelines/settings)).
- **Here:** `build.rs` compiles `swift/` with the system `swiftc`, and
  `src/settings_window.rs` calls its four C functions. Rune still runs the app
  and draws the Map.
- **Remove when:** Rune can show a form of native controls in a window.
- **Check:** review
- **Reviewed:** 2026-12-16

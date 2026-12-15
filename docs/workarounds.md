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

## WA-003: process groups are signalled through /bin/kill

- **Kind:** gap
- **Upstream:** std signals only the child itself (`Child::kill`) and has no
  call for a process group. The libc call is `killpg`.
- **Here:** `mac::signal_group` runs `/bin/kill -SIG -- -PGID`, which needs
  no `unsafe` and no new dependency.
- **Remove when:** std can signal a process group, or macbar takes a
  dependency that wraps `killpg` safely.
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

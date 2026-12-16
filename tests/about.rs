use std::path::Path;

use macbar::about;
use macbar::about_panel::About;
use macbar::mac::{Failure, Subcommand};
use macbar::report::Status;

fn status() -> Status {
    serde_json::from_str(include_str!("fixtures/map/status.json")).expect("status fixture")
}

#[test]
fn the_rune_revision_comes_from_the_lockfile() {
    let lock = include_str!("../Cargo.lock");
    let mut in_rune = false;
    let mut rev = None;
    for line in lock.lines() {
        let line = line.trim();
        if line == "[[package]]" {
            in_rune = false;
        } else if let Some(name) = line.strip_prefix("name = \"") {
            in_rune = name.trim_end_matches('"') == "rune";
        } else if in_rune && let Some(source) = line.strip_prefix("source = \"") {
            let source = source.trim_end_matches('"');
            rev = source
                .split_once("rev=")
                .and_then(|(_, rest)| rest.split('&').next())
                .and_then(|rest| rest.split('#').next())
                .map(str::to_owned);
        }
    }
    let rev = rev.expect("Cargo.lock names rune's revision");
    assert_eq!(about::RUNE_REV, rev);
    assert_eq!(about::rune_rev(), &rev[..7]);
}

#[test]
fn the_links_name_this_version_and_the_decision() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        about::release_url(),
        format!("https://github.com/ranokay/macbar/releases/tag/v{version}")
    );
    assert_eq!(
        about::ADR_URL,
        "https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md"
    );
}

#[test]
fn the_log_link_escapes_what_a_url_cannot_hold() {
    let about = About::new("21", Some(Path::new("/Users/me/Log files/mac#bar.log")));
    let log = about.links.last().expect("a Log link");
    assert_eq!(log.title, "Log");
    assert_eq!(log.target, "file:///Users/me/Log%20files/mac%23bar.log");
}

#[test]
fn the_bundle_asks_for_the_macos_it_was_built_for() {
    let plist = include_str!("../bundle/Info.plist");
    let (_, rest) = plist
        .split_once("<key>LSMinimumSystemVersion</key>")
        .expect("a minimum macOS");
    let minimum = rest.trim_start().strip_prefix("<string>");
    let minimum = minimum.and_then(|rest| rest.split_once("</string>"));
    assert_eq!(
        minimum.map(|(version, _)| version),
        Some(env!("MACOSX_DEPLOYMENT_TARGET"))
    );
}

#[test]
fn the_checkout_abbreviates_only_the_home_directory() {
    assert_eq!(
        about::abbreviate_home(
            Path::new("/Users/me/dotfiles"),
            Some(Path::new("/Users/me"))
        ),
        "~/dotfiles"
    );
    assert_eq!(
        about::abbreviate_home(Path::new("/Users/me"), Some(Path::new("/Users/me"))),
        "~"
    );
    assert_eq!(
        about::abbreviate_home(Path::new("/opt/dotfiles"), Some(Path::new("/Users/me"))),
        "/opt/dotfiles"
    );
    assert_eq!(
        about::abbreviate_home(Path::new("/Users/me/dotfiles"), None),
        "/Users/me/dotfiles"
    );
}

#[test]
fn the_generation_line_shows_generation_and_short_revision() {
    assert_eq!(about::generation_text(None), "not read yet");
    let failure = Failure {
        subcommand: Subcommand::Status,
        reason: "exit 2".to_owned(),
    };
    assert_eq!(about::generation_text(Some(&Err(failure))), "unknown");
    assert_eq!(about::generation_text(Some(&Ok(status()))), "21 · bd31a0a");
    let mut missing_generation = status();
    missing_generation.generation = None;
    assert_eq!(
        about::generation_text(Some(&Ok(missing_generation))),
        "unknown · bd31a0a"
    );
    let mut missing_revision = status();
    missing_revision.revision = None;
    assert_eq!(
        about::generation_text(Some(&Ok(missing_revision))),
        "21 · not recorded"
    );
    let mut short = status();
    short.revision = Some("abc".to_owned());
    short.generation = Some("7".to_owned());
    assert_eq!(about::generation_text(Some(&Ok(short))), "7 · abc");
    let mut unicode = status();
    unicode.revision = Some("abc1234é".to_owned());
    assert_eq!(about::generation_text(Some(&Ok(unicode))), "21 · abc1234");
}

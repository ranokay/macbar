//! The About window's facts: version, Rune revision, checkout and the running
//! generation, kept out of the view so they can be tested without Rune.

use std::path::Path;

use crate::mac::Reading;
use crate::report::Status;

pub const ADR_URL: &str = "https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md";
pub const RUNE_REV: &str = env!("RUNE_REV");

pub fn version_line() -> String {
    format!("Version {} (ad-hoc signed)", env!("CARGO_PKG_VERSION"))
}

pub fn release_url() -> String {
    format!(
        "https://github.com/ranokay/macbar/releases/tag/v{}",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn rune_rev() -> &'static str {
    short(RUNE_REV, 7)
}

/// The checkout as the About window shows it, with the home directory as `~`.
pub fn checkout_display(checkout: &Path) -> String {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    abbreviate_home(checkout, home.as_deref())
}

pub fn abbreviate_home(checkout: &Path, home: Option<&Path>) -> String {
    let Some(home) = home else {
        return checkout.display().to_string();
    };
    match checkout.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => checkout.display().to_string(),
    }
}

/// `generation · short revision`, or what was read when `mac status` has not
/// answered yet or failed.
pub fn generation_text(status: Option<&Reading<Status>>) -> String {
    match status {
        None => "not read yet".to_owned(),
        Some(Err(_)) => "unknown".to_owned(),
        Some(Ok(status)) => {
            let generation = status.generation.as_deref().unwrap_or("unknown");
            let revision = status
                .revision
                .as_deref()
                .map(|revision| short(revision, 7))
                .unwrap_or("not recorded");
            format!("{generation} · {revision}")
        }
    }
}

fn short(text: &str, len: usize) -> &str {
    text.char_indices()
        .nth(len)
        .map_or(text, |(index, _)| &text[..index])
}

//! What About says about this build and the running generation, kept apart
//! from the panel so it can be tested without it.

use std::path::Path;

use crate::mac::Reading;
use crate::report::Status;

pub const ADR_URL: &str = "https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md";
pub const RUNE_REV: &str = env!("RUNE_REV");

pub fn release_url() -> String {
    format!(
        "https://github.com/ranokay/macbar/releases/tag/v{}",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn rune_rev() -> &'static str {
    short(RUNE_REV, 7)
}

/// The path with the home directory as `~`.
pub fn abbreviate_home(path: &Path, home: Option<&Path>) -> String {
    let Some(home) = home else {
        return path.display().to_string();
    };
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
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

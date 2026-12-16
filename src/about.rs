//! The About panel, macOS's own, and what it says about this build and the
//! running generation.

use std::path::Path;

use rune::AboutPanel;

use crate::mac::Reading;
use crate::native;
use crate::report::Status;

pub const RUNE_REV: &str = env!("RUNE_REV");

/// Opens the panel, or brings it to the front, from any thread. `generation`
/// is [`generation_text`].
pub fn show(generation: &str) {
    // The centred lines under the version; the panel's credits are not.
    let lines = format!("Generation {generation}\nBuilt with Rune {}", rune_rev());
    native::on_main(move || {
        let panel = AboutPanel::new()
            .name("Macbar")
            .version(env!("CARGO_PKG_VERSION"))
            // The bundle's build number repeats the version.
            .build("")
            .copyright(lines);
        native::activate();
        if let Err(err) = panel.show() {
            eprintln!("macbar: the About panel did not open: {err}");
        }
    });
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

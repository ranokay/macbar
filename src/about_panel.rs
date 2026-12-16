//! The About panel: the system's own (`orderFrontStandardAboutPanel`), with
//! macbar's version, the running generation and links in its credits. Rune's
//! `AboutPanel` opens the same one, but its credits are plain text: no links,
//! and not centred.

use std::ffi::c_char;
use std::path::Path;

use objc2_foundation::NSURL;
use serde::Serialize;

use crate::{about, native};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct About {
    pub version: &'static str,
    pub lines: Vec<String>,
    pub links: Vec<Link>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Link {
    pub title: &'static str,
    /// A web or `file:` URL.
    pub target: String,
}

impl About {
    /// `generation` is [`about::generation_text`]; `log` is the `--log` file,
    /// when given.
    pub fn new(generation: &str, log: Option<&Path>) -> About {
        let mut links = vec![
            Link {
                title: "Release Notes",
                target: about::release_url(),
            },
            Link {
                title: "Design",
                target: about::ADR_URL.to_owned(),
            },
        ];
        if let Some(log) = log.and_then(file_url) {
            links.push(Link {
                title: "Log",
                target: log,
            });
        }
        About {
            version: env!("CARGO_PKG_VERSION"),
            lines: vec![
                format!("Generation {generation}"),
                format!("Built with Rune {}", about::rune_rev()),
            ],
            links,
        }
    }
}

/// Escapes what a URL cannot hold, such as a space.
fn file_url(path: &Path) -> Option<String> {
    Some(NSURL::from_file_path(path)?.absoluteString()?.to_string())
}

/// Opens the panel, or brings it to the front, from any thread.
pub fn show(about: &About) {
    native::send(about, macbar_about_show);
}

// swift/Bridge.swift
unsafe extern "C" {
    fn macbar_about_show(json: *const c_char);
}

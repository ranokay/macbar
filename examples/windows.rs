//! Draws the native windows to PNG files without showing them, with the
//! arguments Rune gives the Map's example, so one script renders both:
//! `cargo run --example windows -- --snap OUT.png --scene about --theme dark --settle`.

#[path = "../tests/native/mod.rs"]
mod native;

use std::path::Path;
use std::process;
use std::time::Duration;

use macbar::about_panel::{self, About};
use macbar::settings_window::{self, Content, Handlers};
use objc2_app_kit::{
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageFileType, NSWindow,
};
use objc2_foundation::NSDictionary;

const SCENES: [&str; 5] = [
    "settings-general",
    "settings-notifications",
    "settings-problem",
    "settings-error",
    "about",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (out, scene, theme) = match args.as_slice() {
        ["--list-scenes"] => {
            println!("{}", SCENES.join("\n"));
            return;
        }
        [
            "--snap",
            out,
            "--scene",
            scene,
            "--theme",
            theme,
            "--settle",
        ] => (*out, *scene, *theme),
        _ => refuse(
            "usage: windows --list-scenes | --snap OUT.png --scene NAME --theme light|dark --settle",
        ),
    };
    // SAFETY: AppKit's own constants, loaded with the framework.
    let appearance = match theme {
        "light" => unsafe { NSAppearanceNameAqua },
        "dark" => unsafe { NSAppearanceNameDarkAqua },
        _ => refuse(&format!("unknown theme {theme}; known: light, dark")),
    };
    let app = native::start(appearance);
    settings_window::install(Handlers {
        change: Box::new(|_| {}),
        open_file: Box::new(|| {}),
        closed: Box::new(|| {}),
    });
    let content = native::content();
    let pane = match scene {
        "settings-general" => settings(content, 0),
        "settings-notifications" => {
            let mut content = content;
            content.preferences.notify.quiet_hours.enabled = true;
            settings(content, 1)
        }
        "settings-problem" => settings(
            Content {
                problem: Some("~/dotfiles/modules/home/macbar.json: notify.click_opens: unknown variant `maps`, expected `map` or `menu`".to_owned()),
                ..content
            },
            0,
        ),
        "settings-error" => settings(
            Content {
                error: Some("Not saved: ~/dotfiles/modules/home is not writable.".to_owned()),
                ..content
            },
            0,
        ),
        "about" => {
            about_panel::show(&About::new(
                "312 · 299fbfa",
                Some(Path::new("/Users/me/Library/Logs/macbar.log")),
            ));
            None
        }
        _ => refuse(&format!(
            "unknown scene {scene}; known: {}",
            SCENES.join(", ")
        )),
    };
    native::wait(Duration::from_millis(400));
    let window = native::window(&app);
    if let Some(pane) = pane {
        native::select_pane(&window, pane);
    }
    snapshot(&window, Path::new(out));
}

fn settings(content: Content, pane: isize) -> Option<isize> {
    settings_window::show(content);
    Some(pane)
}

fn refuse(message: &str) -> ! {
    eprintln!("windows: {message}");
    process::exit(2);
}

/// The whole window, title bar included, as AppKit draws it.
fn snapshot(window: &NSWindow, to: &Path) {
    // SAFETY: a getter on a live view; the window, which outlives `frame`, owns
    // the frame view.
    let frame = window
        .contentView()
        .and_then(|content| unsafe { content.superview() })
        .expect("the window's frame view");
    let bounds = frame.bounds();
    let image = frame
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("a bitmap");
    frame.cacheDisplayInRect_toBitmapImageRep(bounds, &image);
    // SAFETY: an empty property dictionary is valid for a PNG.
    let png = unsafe {
        image.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .expect("a PNG");
    std::fs::write(to, png.to_vec()).expect("write the PNG");
}

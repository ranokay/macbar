# Settings and About

Settings… (⌘,) opens a native window with two toolbar panes. General sets the menu bar icon, how often this Mac and GitHub are checked, the terminal the menu's commands run in and the editor files open in, and shows where the settings are saved, with Open File. Notifications sets what notifies, what a click opens and quiet hours. A change is saved in the checkout's preferences file at once and takes effect without a restart. About macbar opens the system's About panel: icon, version, running generation, Rune revision and links to the release notes, the design and the log.

## Sub-features

- windows.settings: each control shows the file's value; a change is written to the file in `docs/settings.md`'s layout and takes effect at once (icon, menu, schedule, notifications, the Map's open button); an edit made to the file shows in the open window.
- windows.problem: a missing or invalid file disables the form and names the problem, with Open File; a save that fails puts the old value back and says why, and so does an editor that does not open.
- windows.about: the version, the generation and short revision from `mac status`, the Rune revision from `Cargo.lock`, and the links.
- windows.dock: the Dock icon shows while the Map or Settings is open; ⌘W closes the window in front and ⌘Q closes both, leaving the menu bar item.

## How to get to it (user POV)

- Open the menu and pick Settings… or About macbar.

## Driving it with verify:macbar

- `windows --out DIR` draws every scene over `tests/settings/`, light and dark. Nothing opens on the desktop.
- `cargo test --test native_windows` presses the real controls: an edit reaches Rust with what the window showed, and a control moves only when Rust answers. `tests/store.rs` covers saving.
- For the whole path, `launch --scenario todo --bundle`, open Settings… from the menu, change a control, and read `~/Library/Caches/macbar-verify/checkout/modules/home/macbar.json`.

## Gotchas

- In a drawn scene the window is inactive, so its title and traffic lights are grey, and About shows the example's name with a generic icon: only the bundle has macbar's.
- SwiftUI gives no accessibility tree until an assistive client asks for one, so the test finds the AppKit controls behind the form.

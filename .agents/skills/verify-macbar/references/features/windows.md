# Settings and About

Settings… (⌘,) opens a Rune window with two panes in its toolbar, laid out as System Settings is. General sets the menu bar icon, how often this Mac and GitHub are checked, the terminal the menu's commands run in and the editor files open in, and shows where the settings are saved, with Open File. Notifications sets what notifies, what a click opens and quiet hours. A change is saved in the checkout's preferences file at once and takes effect without a restart. About macbar opens the system's About panel: icon, version, running generation and Rune revision.

## Sub-features

- windows.settings: each control shows the file's value; a pop-up button opens a native menu; a change is written to the file in `docs/settings.md`'s layout and takes effect at once (icon, menu, schedule, notifications, the Map's open button); an edit made to the file shows in the open window.
- windows.problem: a missing or invalid file disables the controls and names the problem, with Open File; a save that fails puts the old value back and says why, and so does an editor that does not open. While macOS hides macbar's notifications, Notifications says so, with a way to System Settings.
- windows.about: the version, the generation and short revision from `mac status`, and the Rune revision from `Cargo.lock`.
- windows.dock: the Dock icon shows while the Map or Settings is open; ⌘W closes the window in front and ⌘Q closes both, leaving the menu bar item.

## How to get to it (user POV)

- Open the menu and pick Settings… or About macbar.

## Driving it with verify:macbar

- `settings --out DIR` renders every scene over `tests/settings/`, light and dark. Nothing opens on the desktop.
- `cargo test --test settings_window` presses the controls headless over a real file, native menus included. `tests/store.rs` covers saving.
- For the whole path, `launch --scenario todo --bundle`, open Settings… from the menu, change a control, and read `~/Library/Caches/macbar-verify/checkout/modules/home/macbar.json`.

## Gotchas

- A headless render has no title bar buttons: macOS draws the real window's.
- The window is as tall as its pane. Rune sizes a `--snap` before it lays the pane out, so `settings` reads the height from `--tree` first and passes it as `--size`.

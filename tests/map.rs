use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use macbar::inventory::{Inventory, Origin};
use macbar::launch::url_path;
use macbar::map::{self, Item, Section};
use macbar::place;
use macbar::report::{DoctorRow, Status, Verdict};
use macbar::settings::{Declared, Preferences};
use macbar::store::SettingsStore;
use macbar::window::{self, Window};
use rune::{Env, Runtime};

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/map")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn inventory() -> Inventory {
    serde_json::from_str(&fixture("inventory.json")).expect("inventory fixture")
}

fn doctor() -> Vec<DoctorRow> {
    serde_json::from_str(&fixture("doctor.json")).expect("doctor fixture")
}

fn status() -> Status {
    serde_json::from_str(&fixture("status.json")).expect("status fixture")
}

fn all() -> Vec<Item> {
    map::items(Some(&inventory()), Some(&Ok(status())), Some(&Ok(doctor())))
}

fn item<'a>(items: &'a [Item], key: &str) -> &'a Item {
    items
        .iter()
        .find(|item| item.key == key)
        .unwrap_or_else(|| panic!("no item {key}"))
}

#[test]
fn every_section_holds_its_part_of_the_inventory() {
    let items = all();
    let count = |section| items.iter().filter(|item| item.section == section).count();
    // Eight doctor rows and seven facts about the running system.
    assert_eq!(count(Section::Status), 15);
    assert_eq!(count(Section::Apps), 24);
    assert_eq!(count(Section::Settings), 15);
    // Three agents and one MCP server.
    assert_eq!(count(Section::Agents), 4);
    assert_eq!(count(Section::Services), 6);
    let mut keys: Vec<&str> = items.iter().map(|item| item.key.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), items.len(), "keys are unique");
}

#[test]
fn apps_group_by_source_and_settings_by_area() {
    let items = all();
    let apps = map::visible(&items, Section::Apps, "");
    let groups: Vec<&str> = map::grouped(&apps)
        .into_iter()
        .map(|(_, group, _)| group)
        .collect();
    assert_eq!(&groups[..3], ["Homebrew casks", "App Store", "nixpkgs"]);
    let casks: Vec<&str> = apps
        .iter()
        .take(4)
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(
        casks,
        [
            "1Password",
            "Microsoft Visual Studio Code",
            "Raycast",
            "Zed"
        ]
    );
    let tilesize = item(&items, "setting:system.defaults.dock.tilesize");
    assert_eq!(tilesize.group, "Dock");
    assert_eq!(tilesize.value.as_deref(), Some("48"));
    assert!(
        tilesize
            .facts
            .contains(&("Writes", "com.apple.dock tilesize = 48".to_owned()))
    );
}

#[test]
fn a_doctor_finding_lands_on_the_item_it_names() {
    let items = all();
    let finding = |key| {
        item(&items, key)
            .finding
            .as_ref()
            .map(|row| row.id.as_str())
    };
    assert_eq!(finding("app:cask:zed"), Some("brew"));
    assert_eq!(
        finding("app:app-store:Blackmagic Disk Speed Test:425264550"),
        Some("mas")
    );
    assert_eq!(
        finding("setting:system.defaults.dock.tilesize"),
        Some("defaults")
    );
    assert_eq!(finding("doctor:launchd"), Some("launchd"));
    assert_eq!(finding("app:cask:1password"), None);
    assert_eq!(finding("setting:system.defaults.dock.autohide"), None);
    assert_eq!(finding("doctor:disk"), None);
}

#[test]
fn undeclared_apps_lead_the_apps_section_and_login_items_join_services() {
    let mut rows = doctor();
    rows.extend(
        serde_json::from_str::<Vec<DoctorRow>>(&fixture("doctor-extra.json")).expect("extra rows"),
    );
    let items = map::items(Some(&inventory()), Some(&Ok(status())), Some(&Ok(rows)));
    let apps = map::visible(&items, Section::Apps, "");
    let groups: Vec<&str> = map::grouped(&apps)
        .into_iter()
        .map(|(_, group, _)| group)
        .collect();
    assert_eq!(&groups[..2], ["Not declared", "Homebrew casks"]);
    let stray = item(&items, "undeclared:Found'er");
    assert_eq!(
        stray.value, None,
        "the group says it; a value would read as a version"
    );
    assert_eq!(
        stray.finding.as_ref().map(|row| row.id.as_str()),
        Some("apps")
    );
    assert_eq!(apps.len(), 26);

    let services = map::visible(&items, Section::Services, "");
    let login: Vec<&str> = services
        .iter()
        .filter(|item| item.group == "Starts at login or in the background")
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(
        login,
        ["Kumo", "Raycast", "Zed"],
        "sorted, once each whatever the case"
    );
    assert_eq!(
        item(&items, "login:Kumo")
            .finding
            .as_ref()
            .map(|row| row.id.as_str()),
        Some("login"),
        "the gone app carries the warning"
    );
    assert_eq!(item(&items, "login:Raycast").finding, None);
    assert_eq!(
        item(&items, "login:Zed")
            .finding
            .as_ref()
            .map(|row| row.id.as_str()),
        Some("login"),
        "the detail names the other spelling"
    );
    assert_eq!(
        map::visible(&items, Section::Services, "kumo").len(),
        3,
        "the two items whose finding names Kumo, and the doctor row"
    );
}

#[test]
fn an_ok_apps_row_and_a_row_without_items_add_nothing() {
    let mut rows = doctor();
    rows.extend(
        serde_json::from_str::<Vec<DoctorRow>>(
            r#"[
              { "id": "apps", "status": "ok", "detail": "9 apps, each from a declared cask", "items": ["ignored"] },
              { "id": "login", "status": "unknown", "detail": "sfltool dumpbtm failed" }
            ]"#,
        )
        .expect("rows"),
    );
    let items = map::items(Some(&inventory()), Some(&Ok(status())), Some(&Ok(rows)));
    assert_eq!(map::visible(&items, Section::Apps, "").len(), 24);
    assert_eq!(map::visible(&items, Section::Services, "").len(), 6);
}

#[test]
fn a_name_is_found_only_whole() {
    assert!(place::mentions("missing casks: zed", "zed"));
    assert!(place::mentions(
        "missing casks: zed zed-preview",
        "zed-preview"
    ));
    assert!(!place::mentions("missing casks: zed-preview", "zed"));
    assert!(!place::mentions("missing casks: notzed", "zed"));
    assert!(place::mentions(
        "2 of 84 drifted: com.apple.dock.tilesize=64 (want 48);com.apple.dock.autohide=0 (want 1)",
        "com.apple.dock.autohide="
    ));
    assert!(!place::mentions(
        "drifted: com.apple.dock.tilesizex=1",
        "com.apple.dock.tilesize="
    ));
    assert!(place::mentions(
        "missing: Stempel (1638437641); run mac apply",
        "(1638437641)"
    ));
    assert!(!place::mentions("anything", ""));
}

#[test]
fn search_spans_every_section_and_needs_every_term() {
    let items = all();
    let found = |query| -> Vec<&str> {
        map::visible(&items, Section::Status, query)
            .into_iter()
            .map(|item| item.key.as_str())
            .collect()
    };
    let dock = found("Dock");
    assert!(
        dock.contains(&"doctor:defaults"),
        "the drift row names the dock"
    );
    assert!(dock.contains(&"setting:system.defaults.dock.autohide"));
    assert_eq!(
        found("dock icons"),
        ["setting:system.defaults.dock.tilesize"]
    );
    assert_eq!(found("ATUIN"), ["service:sh.atuin.daemon"]);
    assert!(found("no such thing anywhere").is_empty());
    assert_eq!(map::visible(&items, Section::Apps, "  ").len(), 24);
}

#[test]
fn the_count_bar_counts_apps_and_agents_by_source() {
    let items = all();
    let counts = map::source_counts(&items.iter().collect::<Vec<_>>());
    assert_eq!(counts[0], ("nixpkgs".to_owned(), 7));
    // One package and three agents come from llm-agents.
    assert!(counts.contains(&("llm-agents".to_owned(), 4)));
    assert!(counts.contains(&("cask".to_owned(), 4)));
    assert_eq!(counts.iter().map(|(_, count)| count).sum::<usize>(), 27);
}

#[test]
fn status_reports_what_it_could_not_read() {
    let failure = macbar::mac::Failure {
        subcommand: macbar::mac::Subcommand::Doctor,
        reason: "exit 2: no expectations".to_owned(),
    };
    let items = map::items(None, None, Some(&Err(failure)));
    let doctor = item(&items, "doctor");
    assert_eq!(doctor.value.as_deref(), Some("failed"));
    assert_eq!(
        doctor
            .finding
            .as_ref()
            .map(|row| (row.status, row.detail.as_str())),
        Some((Verdict::Unknown, "exit 2: no expectations"))
    );
    assert_eq!(
        item(&items, "status:pending").value.as_deref(),
        Some("not read yet")
    );
}

#[test]
fn a_line_is_found_outside_comments() {
    let text = "# hk: pinned in packages/hk.nix\n  _1password-cli\n  bat # cat\n  inputs.self.packages.x.hk\n";
    assert_eq!(place::locate(text, "hk"), Some(4));
    assert_eq!(place::locate(text, "1password-cli"), Some(2));
    assert_eq!(place::locate(text, "cat"), None);
    assert_eq!(place::locate(text, "password-cli"), None);
}

#[test]
fn lines_are_resolved_from_the_checkout() {
    let checkout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("map-checkout");
    fs::create_dir_all(checkout.join("modules/home")).expect("checkout");
    fs::write(
        checkout.join("modules/home/packages.nix"),
        "{ pkgs, ... }:\n{\n  home.packages = with pkgs; [\n    bat\n    jq\n  ];\n}\n",
    )
    .expect("packages.nix");
    let mut inventory = inventory();
    place::resolve_lines(&mut inventory, &checkout);
    let line = |name: &str| {
        inventory
            .apps
            .iter()
            .find(|app| app.name == name)
            .and_then(|app| app.origin.line)
    };
    assert_eq!(line("bat"), Some(4));
    assert_eq!(line("jq"), Some(5));
    // Declared with a line already, or in a file the checkout lacks.
    assert_eq!(line("zed"), Some(105));
    assert_eq!(line("uv"), None);
    fs::remove_dir_all(&checkout).expect("clean up");
}

#[test]
fn the_editor_opens_the_file_at_its_line_when_one_is_known() {
    let origin = |file: Option<&str>, line| Origin {
        file: file.map(str::to_owned),
        line,
        via: None,
    };
    let checkout = Path::new("/Users/me/my dotfiles");
    let declared = Declared::parse(include_str!("settings/declared.json")).expect("declared");
    let code = &declared.editors["VS Code"];
    let expected_args = |target: &str| {
        vec![
            OsString::from("-n"),
            OsString::from("-b"),
            OsString::from("com.microsoft.VSCode"),
            OsString::from("--args"),
            OsString::from("--goto"),
            OsString::from(target),
        ]
    };
    assert_eq!(
        place::editor_args(
            checkout,
            &origin(Some("modules/darwin/homebrew.nix"), Some(105)),
            code
        ),
        Some(expected_args(
            "/Users/me/my dotfiles/modules/darwin/homebrew.nix:105"
        ))
    );
    assert_eq!(
        place::editor_args(checkout, &origin(Some("flake.nix"), None), code),
        Some(expected_args("/Users/me/my dotfiles/flake.nix"))
    );
    assert_eq!(
        place::editor_args(
            Path::new("/Users/me/work:12"),
            &origin(Some("flake.nix"), Some(3)),
            code
        ),
        Some(expected_args("/Users/me/work:12/flake.nix"))
    );
    assert_eq!(
        place::editor_args(checkout, &origin(None, None), code),
        None
    );

    let zed = &declared.editors["Zed"];
    assert_eq!(
        place::editor_args(
            checkout,
            &origin(Some("modules/darwin/homebrew.nix"), Some(105)),
            zed
        ),
        Some(
            [
                "-b",
                "dev.zed.Zed",
                "zed://file/Users/me/my%20dotfiles/modules/darwin/homebrew.nix:105"
            ]
            .map(OsString::from)
            .to_vec()
        )
    );
}

fn press(rt: &mut Runtime<Window>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key} on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.1);
}

fn store() -> SettingsStore {
    SettingsStore::defaults()
}

fn opened() -> Window {
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        store(),
        |_, _, _, _| Ok(()),
    );
    state.set_signals(Some(Ok(status())), Some(Ok(doctor())));
    state.set_inventory(Ok(inventory()));
    state
}

#[test]
fn the_window_shows_a_section_selects_an_item_and_opens_its_file() {
    let mut rt = Runtime::new(opened(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    press(&mut rt, "section:apps");
    assert_eq!(rt.state.section, Section::Apps);
    press(&mut rt, "item:app:cask:zed");
    assert_eq!(rt.state.selected.as_deref(), Some("app:cask:zed"));
    assert!(rt.find("finding").is_some(), "the brew finding shows");
    press(&mut rt, "open");
    assert_eq!(
        rt.state.last_opened.as_deref(),
        Some(
            &[
                OsString::from("-n"),
                OsString::from("-b"),
                OsString::from("com.microsoft.VSCode"),
                OsString::from("--args"),
                OsString::from("--goto"),
                OsString::from("/Users/me/dotfiles/modules/darwin/homebrew.nix:105")
            ][..]
        )
    );
}

#[test]
fn picking_a_section_ends_a_search() {
    let mut state = opened();
    state.query = rune::TextEdit::new("dock");
    let mut rt = Runtime::new(state, window::view, window::SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(
        rt.find("item:setting:system.defaults.dock.autohide")
            .is_some()
    );
    assert!(rt.find("item:doctor:defaults").is_some());
    press(&mut rt, "section:services");
    assert_eq!(rt.state.section, Section::Services);
    assert_eq!(rt.state.query.text, "");
    assert!(rt.find("item:service:sh.atuin.daemon").is_some());
    assert!(
        rt.find("item:setting:system.defaults.dock.autohide")
            .is_none()
    );
}

#[test]
fn a_missing_code_is_shown_under_the_button() {
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        store(),
        |name, _, _, _| Err(format!("{name} did not start")),
    );
    state.set_signals(Some(Ok(status())), Some(Ok(doctor())));
    state.set_inventory(Ok(inventory()));
    state.show_section(Section::Apps);
    state.selected = Some("app:cask:zed".to_owned());
    let mut rt = Runtime::new(state, window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(rt.find("open-error").is_none());
    press(&mut rt, "open");
    assert!(
        rt.state
            .open_error
            .as_deref()
            .is_some_and(|error| error.starts_with("VS Code did not start")),
        "{:?}",
        rt.state.open_error
    );
    assert!(rt.find("open-error").is_some(), "the error shows");
}

#[test]
fn an_open_failure_belongs_to_the_item_it_was_for() {
    let mut rt = Runtime::new(opened(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    press(&mut rt, "section:apps");
    press(&mut rt, "item:app:cask:zed");
    press(&mut rt, "open");
    let first = rt.state.last_opened.clone().expect("code ran");
    press(&mut rt, "open");
    let args = rt.state.last_opened.clone().expect("code ran again");
    assert_eq!(first, args);
    rt.update_if(|window, _| {
        window.open_error = None;
        true
    });
    assert!(
        !rt.update_if(move |window, _| window.open_failed(&first, "late".to_owned())),
        "a failure of an earlier click is dropped"
    );
    // As the thread waiting on `code` reports a non-zero exit.
    let failed = args.clone();
    assert!(rt.update_if(move |window, _| window.open_failed(&failed, "late".to_owned())));
    rt.frame(0.1);
    assert!(rt.find("open-error").is_some(), "a late failure shows");
    press(&mut rt, "item:app:cask:raycast");
    assert_eq!(rt.state.open_error, None, "another item starts clean");
    assert!(rt.find("open-error").is_none());
    assert!(
        !rt.update_if(move |window, _| window.open_failed(&args, "late".to_owned())),
        "a failure for an item no longer selected is dropped"
    );
    assert_eq!(rt.state.open_error, None);
}

#[test]
fn source_badges_show_only_where_the_items_have_sources() {
    let mut rt = Runtime::new(opened(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(rt.find("counts").is_none(), "Status has no sources");
    press(&mut rt, "section:apps");
    assert!(rt.find("count:cask").is_some());
    press(&mut rt, "section:agents");
    assert!(rt.find("count:llm-agents").is_some());
    assert!(
        rt.find("count:cask").is_none(),
        "agents count only their own"
    );
    press(&mut rt, "section:settings");
    assert!(rt.find("counts").is_none());
}

#[test]
fn a_section_not_read_yet_has_no_count() {
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        store(),
        |_, _, _, _| Ok(()),
    );
    state.set_signals(Some(Ok(status())), Some(Ok(doctor())));
    let mut rt = Runtime::new(state, window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    let count = |section: &str| {
        let row = format!("section:{section}");
        rt.elements()
            .into_iter()
            .find(|info| info.key.as_deref() == Some("count") && info.path.contains(&row))
            .and_then(|info| info.text)
    };
    assert_eq!(
        count("apps").as_deref(),
        Some(""),
        "no count before the inventory"
    );
    assert_eq!(count("status").as_deref(), Some("15"));
}

#[test]
fn descriptions_lose_double_spaces_but_keep_their_lines() {
    let items = all();
    let tilesize = item(&items, "setting:system.defaults.dock.tilesize");
    assert_eq!(
        tilesize.description.as_deref(),
        Some("Size of the icons in the dock. The default is 64.")
    );
    let click = item(
        &items,
        "setting:system.defaults.WindowManager.EnableStandardClickToShowDesktop",
    );
    assert!(
        click
            .description
            .as_deref()
            .is_some_and(|text| text.starts_with("Click wallpaper to reveal desktop\n")),
        "{:?}",
        click.description
    );
}

#[test]
fn the_map_button_and_open_follow_the_current_store_editor() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("map-live-editor");
    if root.exists() {
        fs::remove_dir_all(&root).expect("clear scratch");
    }
    let checkout = root.join("dotfiles");
    let preferences_path = checkout.join("modules/home/macbar.json");
    fs::create_dir_all(preferences_path.parent().expect("parent")).expect("checkout");
    fs::write(&preferences_path, include_str!("settings/preferences.json")).expect("preferences");
    let declared = Declared::parse(include_str!("settings/declared.json")).expect("declared");
    let store = SettingsStore::new(&checkout, declared).expect("store");
    let mut state = Window::new(checkout.clone(), store.clone(), |_, _, _, _| Ok(()));
    state.set_signals(Some(Ok(status())), Some(Ok(doctor())));
    state.set_inventory(Ok(inventory()));
    state.show_section(Section::Apps);
    state.selected = Some("app:cask:zed".to_owned());
    let mut rt = Runtime::new(state, window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(
        rt.elements()
            .into_iter()
            .any(|info| info.text.as_deref() == Some("Open in VS Code")),
        "the button names the current editor"
    );

    let from = include_str!("settings/preferences.json");
    let to = from.replace("\"editor\": \"VS Code\"", "\"editor\": \"Zed\"");
    store
        .apply(
            &Preferences::parse(from).expect("what it holds"),
            Preferences::parse(&to).expect("an edit of it"),
        )
        .expect("the edit is saved");
    assert!(rt.update_if(|window, _| window.has_shown()));
    rt.frame(0.1);
    assert!(
        rt.elements()
            .into_iter()
            .any(|info| info.text.as_deref() == Some("Open in Zed")),
        "the button follows the store"
    );
    press(&mut rt, "open");
    assert_eq!(
        rt.state.last_opened.as_deref(),
        Some(
            &[
                "-b".into(),
                "dev.zed.Zed".into(),
                OsString::from(format!(
                    "zed://file{}:105",
                    url_path(&checkout.join("modules/darwin/homebrew.nix"))
                )),
            ][..]
        )
    );
    fs::remove_dir_all(root).expect("clean up");
}

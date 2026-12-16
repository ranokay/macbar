# Settings

macbar reads two files, both from the dotfiles:

- the **declared settings**, which Nix generates and the launchd agent passes
  as `--settings <path>`: which terminals and editors macbar can use and how
  each is started. macbar only reads this file.
- the **preferences**, a JSON file in the dotfiles checkout that the declared
  settings name: everything the Settings window changes. macbar reads it at
  start, rereads it when it changes, and writes it when you change something in
  the window. It is the only file macbar writes
  ([ADR 0022](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0022-macbar-preferences.md)).

Both are parsed strictly: every field is required, unknown fields are refused,
every closed value is an enum, and an error names the offending field.

## Declared settings

```json
{
  "preferences": "modules/home/macbar.json",
  "terminals": {
    "Terminal": {
      "bundle_id": "com.apple.Terminal",
      "actions": {
        "apply": { "run": ["/usr/bin/open", "-a", "Terminal", "/path/to/mac-apply.command"] },
        "pull": { "run": ["/usr/bin/open", "-a", "Terminal", "/path/to/mac-pull.command"] },
        "diff": { "run": ["/usr/bin/open", "-a", "Terminal", "/path/to/mac-diff.command"] },
        "doctor": { "run": ["/usr/bin/open", "-a", "Terminal", "/path/to/mac-doctor.command"] }
      }
    },
    "Warp": {
      "bundle_id": "dev.warp.Warp-Stable",
      "actions": {
        "apply": { "open": "warp://tab_config/mac_apply?new_window=true" },
        "pull": { "open": "warp://tab_config/mac_pull?new_window=true" },
        "diff": { "open": "warp://tab_config/mac_diff?new_window=true" },
        "doctor": { "open": "warp://tab_config/mac_doctor?new_window=true" }
      }
    }
  },
  "editors": {
    "VS Code": {
      "bundle_id": "com.microsoft.VSCode",
      "run": ["/usr/bin/open", "-n", "-b", "com.microsoft.VSCode", "--args", "--goto", "{file}"]
    },
    "Zed": {
      "bundle_id": "dev.zed.Zed",
      "run": ["/usr/bin/open", "-b", "dev.zed.Zed", "zed://file{file}"]
    }
  }
}
```

Invalid declared settings are a startup error: macbar prints it and exits with
status 2. Without `--settings`, macbar declares Warp, VS Code and Zed as above.

### `preferences`

The preferences file, relative to the checkout; no `..`.

### `terminals`

The terminals the menu's four commands can run in, by the name the Settings
window shows. At least one.

- `bundle_id`: the app whose icon the window shows beside the name.
- `actions`: how each command starts, one entry each for `apply`, `pull`,
  `diff` and `doctor`:
  - `{ "open": "<target>" }` passes the target unchanged to `/usr/bin/open`: a
    URL or a path.
  - `{ "run": ["<program>", "<argument>", …] }` starts the program directly,
    with no shell. The program is an absolute path.

  The menu's Pull and apply… runs `mac apply --pull`. If an action does not
  start, macbar posts a notification naming the `mac` command to run by hand.

### `editors`

The editors the Map and the Settings window can open a file in, by the name
they show. At least one.

- `bundle_id`: as for a terminal.
- `run`: the program, an absolute path, and its arguments. They hold `{file}`
  exactly once, which becomes `<path>:<line>`, or `<path>` when no line is
  known or the path itself holds a colon. In a URL, such as
  `zed://file{file}`, the path is percent-encoded.

Start an editor through `/usr/bin/open`, as the Dock does, rather than through
its command-line launcher. [VS Code](https://code.visualstudio.com/docs/supporting/faq#_resolving-shell-environment-fails)
and [Zed](https://zed.dev/docs/environment) read your login shell's environment
when they start as an app, but take the caller's when their launcher starts
them, and a launchd agent's is nearly empty.

## Preferences

```json
{
  "icon": "template",
  "checks": {
    "mac_minutes": 15,
    "github_minutes": 30
  },
  "notify": {
    "doctor_fails": true,
    "doctor_warns": false,
    "update_passing": false,
    "login_waiting": true,
    "click_opens": "map",
    "quiet_hours": {
      "enabled": false,
      "from": "22:00",
      "to": "08:00"
    }
  },
  "terminal": "Warp",
  "editor": "VS Code"
}
```

The values above are the defaults, with the first declared terminal or editor
when Warp or VS Code is not declared.

A change takes effect at once, whether the window or an editor made it. macbar
replaces the file in one step, in exactly this layout, which is also how the
dotfiles format it. It never commits: the change waits in the checkout for your
next commit.

When the file is missing or invalid, macbar keeps the last values it read, or
the defaults at start, names the problem in the Settings window, and disables
the form there, so an edit never replaces a file it could not read.

- `icon`: `"template"` follows the menu bar's colour, with the red alert on a
  problem. `"colour"` tints every state: green for all clear, yellow for
  something to do, grey for can't tell, red for a problem.
- `checks.mac_minutes`: how often `mac status` and `mac doctor` are read: `5`,
  `15` or `30`. A wake, a new HEAD and a new generation are read at once.
- `checks.github_minutes`: how often `mac updates` asks GitHub: `15`, `30` or
  `60`.
- `notify.doctor_fails`: a doctor row starts failing. One notification per
  newly failing set.
- `notify.doctor_warns`: a doctor row starts warning.
- `notify.update_passing`: an update PR's checks turn passing after macbar saw
  them pending or failing. A PR first seen already passing is not announced.
- `notify.login_waiting`: the `session` doctor row starts warning, because a
  setting waits for a logout. While it is on, `doctor_warns` leaves that row
  out.
- `notify.click_opens`: what clicking a notification opens: `"map"` or
  `"menu"`.
- `notify.quiet_hours`: while `enabled`, nothing is announced from `from` until
  `to`, both `HH:MM` on a 24-hour clock. An end before the start crosses
  midnight, and equal times mean the whole day. What happens in quiet hours is
  not announced later. An action that could not start still notifies: it
  answers a click.
- `terminal`, `editor`: the name of a declared terminal and a declared editor.

## Checking both files

```sh
macbar --check-settings <path> --checkout <dotfiles checkout>
```

Reads the declared settings at `<path>` and the preferences they name in the
checkout, prints `ok` and exits 0, or prints the error and exits 2. The
dotfiles' `macbar-settings` check runs it.

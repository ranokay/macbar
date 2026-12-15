# Settings

macbar reads one JSON settings file that the dotfiles generate and pass as
`--settings <path>`. macbar never writes the file or the Mac's configuration;
the Settings window shows these values read-only, and its "Edit…" button opens
`<checkout>/<declared_in>` in the configured editor.

Without `--settings`, macbar uses the defaults below.

## Format

```json
{
  "declared_in": "modules/home/macbar.nix",
  "checks": { "mac_minutes": 15, "github_minutes": 30 },
  "notify": {
    "doctor_fails": true,
    "doctor_warns": false,
    "update_passing": false,
    "login_waiting": false,
    "click_opens": "map",
    "quiet_hours": null
  },
  "terminal": "Warp",
  "actions": {
    "apply": { "open": "warp://tab_config/mac_apply?new_window=true" },
    "pull": { "open": "warp://tab_config/mac_pull?new_window=true" },
    "diff": { "open": "warp://tab_config/mac_diff?new_window=true" },
    "doctor": { "open": "warp://tab_config/mac_doctor?new_window=true" }
  },
  "editor": { "kind": "vscode", "command": "/path/to/code" },
  "icon": "template"
}
```

The file is parsed strictly with serde: every field is required, unknown fields
are rejected, every closed value is an enum, and an error names the offending
field. Invalid settings are a startup error: macbar prints the error and exits
with status 2.

The dotfiles flake check can validate its generated file with:

```sh
macbar --check-settings <path>
```

It only parses and validates: it prints `ok` and exits 0, or prints the error
and exits 2.

## Fields

### `declared_in`

A path relative to the checkout that "Edit…" opens. Must be relative and may
not contain `..`. Default: `"modules/home/macbar.nix"`.

### `checks`

- `mac_minutes`: how often local signals (`mac status`, `mac doctor`) are read.
  One of `5`, `15` or `30`. Default: `15`.
- `github_minutes`: how often `mac updates` is read. One of `15`, `30` or `60`.
  Default: `30`.

Waking the Mac, a new HEAD or a new generation still checks the local signals
at once.

### `notify`

Each rule posts only on a transition, never repeatedly while the condition
stays true. Turning a rule off stops its notifications.

- `doctor_fails`: a doctor row starts failing (`fail`). One notification per
  newly failing set. Default: `true`.
- `doctor_warns`: a doctor row starts warning (`warn`). Default: `false`.
- `update_passing`: an update PR's checks become `passing` after being seen
  `pending` or `failing` in an earlier reading. A PR first seen already passing
  is a baseline, not a transition; an unreadable `mac updates` keeps the last
  known checks. Default: `false`.
- `login_waiting`: the doctor `session` row turns `warn`, meaning a setting
  waits for a logout and login. Default: `false`. When `login_waiting` is on,
  the `session` row is left out of the warns notice so only "Log out to
  finish" posts.
- `click_opens`: what clicking a notification opens: `"map"` (the Map, failing
  rows first) or `"menu"` (pops the menu bar item's menu open). Default:
  `"map"`.
- `quiet_hours`: `null` or `{ "from": "HH:MM", "to": "HH:MM" }` in local time,
  using a 24-hour clock. The window is `[from, to)` and may cross midnight; a
  window whose `from` equals `to` is empty. Inside it none of the rules above
  posts, and a transition seen during the window is not replayed afterwards.
  A notice that answers a click, such as an action that could not start,
  still posts: someone is there to read it. Default: `null`.

### `terminal`

A non-empty display name for the terminal actions run in ("Warp", "Terminal",
"Rex"). Display only; it does not choose a program. Default: `"Warp"`.

### `actions`

`apply`, `pull`, `diff` and `doctor`, each starting one `mac` terminal action.
Each is exactly one of:

- `{ "open": "<URL or .command path>" }`: passed unchanged to `/usr/bin/open`.
- `{ "run": ["<absolute program>", "arg", ...] }`: spawned directly with no
  shell. The program must be an absolute path and the list must not be empty.

Defaults: every action opens its Warp Tab Config URL,
`warp://tab_config/mac_<action>?new_window=true` (the pull action's `mac_pull`
tab runs `mac apply --pull`). If an action fails to start, macbar still
notifies with the `mac` command to run by hand.

### `editor`

- `kind`: `"vscode"` or `"zed"`.
- `command`: the absolute path of the editor's CLI. With VS Code, a file opens
  with `code --goto <path>[:line]` when a line is known and `code <path>`
  otherwise; with Zed it opens with `<command> <path>[:line]`. A path holding
  `:` opens without a line.

Default: `{ "kind": "vscode", "command": "code" }`, looking up `code` on PATH.
The default is the one command that is not an absolute path; a file that sets
`editor.command` must use an absolute path.

### `icon`

- `"template"`: follows the menu bar's colour: a monochrome glyph, with the red
  alert on a problem. Default.
- `"colour"`: tints every state — green for all clear, yellow for something to
  do, grey for can't tell, red for a problem — and is not a template image.

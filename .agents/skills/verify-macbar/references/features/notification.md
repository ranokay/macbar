# Problem notification

macbar posts "Your Mac needs attention" when a doctor row starts failing: one row names itself and its detail, several list their names. Each new failure posts once; a row that recovers and fails again posts again. `--settings` chooses whether doctor warnings, an update PR's checks turning passing, and the doctor `session` row turning warn also notify; only transitions notify, quiet hours suppress without replay, and a click opens the Map or the menu. A terminal action that cannot start posts "Could not start the command" with the `mac` command to run by hand. Only the bundled app can post; macOS asks for permission on the first launch.

## Sub-features

- notification.post: a newly failing row posts once.
- notification.click: clicking the notification opens the Map.
- notification.warp: a failed Warp hand-off names the command.
- notification.grant: the grant survives a new ad-hoc signature and a new Nix store path.

## How to get to it (user POV)

- The banner appears at the top right of the screen.

## Driving it with verify:macbar

Preconditions: baseline; notifications for Macbar allowed in System Settings › Notifications.

- `launch --scenario problem --bundle`; the log shows `notification permission Allowed`, then `notified: nix-daemon: the Nix daemon is not running` once macOS has accepted the post, and nothing posts again while the same row keeps failing.
- To see the banner itself, ask the user to watch the top right of the screen while you launch.

## Gotchas

- A plain `cargo build` binary is not an app bundle; the log says "notifications need macbar to run from its app bundle" and nothing posts.
- The permission prompt belongs to the user; ask them to click Allow.
- cua-driver does not list Notification Center's windows, so the banner cannot be captured on its own, and a crop of the desktop shows whatever the user has open there. Do not capture it.
- A Focus mode or the Notifications settings for Macbar can hide the banner while the post still succeeds.

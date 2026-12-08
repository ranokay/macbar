# Problem notification

macbar posts one notification, "Your Mac needs attention", with the problem's reasons, when the icon enters the problem state. Only the bundled app can post; macOS asks for permission on the first launch.

## Sub-features

- notification.post: entering the problem state posts once.
- notification.grant: the grant survives a new ad-hoc signature and a new Nix store path.

## How to get to it (user POV)

- The banner appears at the top right of the screen.

## Driving it with verify:macbar

Preconditions: baseline; notifications for Macbar allowed in System Settings › Notifications.

- `launch --scenario problem --bundle`; the log shows `notification permission Allowed`, then `notified: 1 doctor finding, 12 GiB free` once macOS has accepted the post, and nothing posts again while the state stays a problem.
- To see the banner itself, ask the user to watch the top right of the screen while you launch.

## Gotchas

- A plain `cargo build` binary is not an app bundle; the log says "notifications need macbar to run from its app bundle" and nothing posts.
- The permission prompt belongs to the user; ask them to click Allow.
- cua-driver does not list Notification Center's windows, so the banner cannot be captured on its own, and a crop of the desktop shows whatever the user has open there. Do not capture it.
- A Focus mode or the Notifications settings for Macbar can hide the banner while the post still succeeds.

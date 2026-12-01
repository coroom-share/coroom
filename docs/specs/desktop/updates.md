# coroom desktop: new version (`ui::screens::updates`)

## overview

The new version in the interface: the home notice, the rows of Settings → About, and the notice for
when the app and the server have different versions (on home and when checking a server). What is
done at each moment is decided by `crate::update::Updater`; this module only shows it and turns each
button into its command. Items carry no doc comments: documentation lives in this spec.

While downloading, home shows nothing: the progress is in About. On home these notices do not go in
the tray (which is for what arrives from someone and expires): the different-versions one, which
prevents using the server, goes at the very top, and the new-version ones at the end of the page,
each with its tone (information, warning or error).

## update

- `Msg::{CheckNow, Retry, Restart, UpdateNow, OpenFolder(folder), Auto(on)}`: what is pressed in the
  notices and in About: "Check now", "Retry", "Restart and update", "Update and restart" or "Download
  and update" (different versions), "Open the folder" (it cannot update in it), "Update
  automatically". `on(msg)` wraps it.
- `update(app, msg)`: what each button does.
- `version(app)`: the known version, for the texts. `release_url(app)`: the new version's page (or
  the releases page). `megabytes(bytes)`: whole megabytes, as in the sketch ("61 MB").

## buttons

- `restart_button(app, label, kind)`: "Restart and update" (or "Update and restart"), disabled with a
  room open and with its reason on hover. `news_button`, `see_button(app, kind)`, `folder_button`: the
  other actions. `kind` is primary only where the update is what the view exists for (Settings →
  Updates, Add server with different versions); on Home it is normal, since Share is its primary.
- `notice`: a notice with icon, title, text and actions on the right (the one in the sketch).

## banners

- `home_banner(app)`: the home notice, when there is one to show; its buttons are normal.
- `capitalized(text)`: the text with its first letter upper case (an error that opens the sentence).
- Failures show `update::update_text(err)` (the `errors.ftl` sentence of the `UpdateError` kind)
  and installs that failed `update::install_text()` (a generic sentence; the
  saved reason only goes to the log): never the raw text. The producers give the kind: Flatpak's
  own install failure and the zip staging are `Install`, the portal and runtime set-up `Other`.
- `protocol_banner(app, host, gap, kind)`: the different-versions notice for the server `host`, its
  action of the button `kind` (normal on Home, primary on Add server, where "Check" turns normal). Without
  knowing the new version yet, or when this copy does not install by itself, the action is the new
  version's page (or the releases page). While the new version downloads the text says so (with its
  percentage), not that an update is needed: it is already happening.

## status

- `downloading_text(app, progress)`: "Downloading coroom 2.1.0 · 34 % of 61 MB" (without the size when
  unknown). `bar(progress, paused)`: the progress bar.
- `status(app)`: the text and the action of the "Status" row of About's updates. Built by hand, or with
  "Update automatically" off: the notice from before.
- `auto_switch(app)`: "Update automatically": the switch, off and untouchable when this copy cannot
  install by itself (MSIX, built by hand) or when new versions are not checked.

## files

All under `apps/desktop/src/ui/screens/updates/`. `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `update.rs` | `Msg`, `update` and text helpers |
| `buttons.rs` | The notice buttons and `notice` |
| `banners.rs` | `home_banner`, `protocol_banner` |
| `status.rs` | About's status row, progress and `auto_switch` |
| `shots.rs` | Screenshot states of the new version (the sketch's: coroom 2.0.6 with 2.1.0 published, a 61 MB zip): up to date (last check 3 h ago), checking, downloading 34 %, paused by an open room, ready (with or without a room), download failed, unwritable folder, downloaded but not installable (not downloaded again by itself), MSIX with 2.1.0 published, and the account's server on another protocol (`newer`: a newer one than this app; the waiting room does not connect, so the server shows offline) |

## tests

The screen has no tests of its own; its states are exercised by the screenshot scenes
(`cargo test -p coroom --test shots`) and by the home and settings tests that use them.

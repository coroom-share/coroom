# coroom-android: update

Part of [coroom-android](../android.md). The new version on Android: check GitHub releases,
download the APK to the app's cache, verify its SHA-256 and let the interface hand it to the system
installer (`PackageInstaller`). The rules (when to download, pausing with an open room, when it
can be installed) are those of `coroom_session::update::Updater`, the same as on the desktop.

The interface receives the whole state on every change (`update` event) and, when it is time to
install, `update_install` with the APK path.

## State (`update` event)

`state` is `idle`, `notice`, `downloading`, `paused`, `ready` or `failed`; plus the new version if
known, its page (or the releases page), this version, progress 0–100, the APK size if known, why
the download failed (`failed`), why it is paused (`room`: a room is open; `metered`: the network
has a data limit), whether a room is open, whether it can be installed now, the "Update
automatically" and "Check for new versions" switches, whether a check is running, the last check
that answered (seconds since 1970) and why the last check failed.

## Configuration (`update_configure`)

What the interface stores and passes at start: the download folder (in the app's cache), "Check
for new versions", "Update automatically", the interval in hours, the last check that answered,
and whether this build can install release APKs (a debug build, signed with another key, only
notifies: `notice_only`).

## Rules

- Unconfigured, checking is off: only manual checks. Right after a check nothing happens until the
  next interval; an error does not erase what was known; turning checking off forgets everything.
- At start, APKs of this version or older (already installed) and their partial downloads are
  deleted; a newer complete APK downloaded before the app closed is offered again on the first
  check, without waiting for the interval (once).
- A manual check with checking off only answers. An extra check outside the interval (the app is
  older than the server) runs if checking is on, the new version is not yet known and no such check
  ran in the last hour.
- On a metered network automatic downloads wait; a manual one does not. With a room open the
  download pauses and resumes on leaving; a ready version is not installed until leaving ("Install
  now" answers why not).
- A release that does not carry the APK yet (it is uploaded after publishing) is not an error: it
  is checked again in an hour without a notice.
- Downloads run one at a time on their own thread; a generation number rises with each new download
  and each discard, so what an earlier one reports is dropped, and a discard deletes before the next
  download starts. Progress is reported per percent point only.
- Without "Update automatically", "Download and update" does nothing (it is "View").
- APK names: `coroom-X.Y.Z-android.apk` and partial downloads
  `coroom-X.Y.Z-android.apk.<abbreviated SHA-256>.part` both map to version `X.Y.Z`.

## Public items

| Item | What it does | Test |
|---|---|---|
| `CURRENT` | This build's version (`CARGO_PKG_VERSION`) | `update::tests::a_newer_downloaded_apk_is_offered_again_and_old_ones_go` |
| `CANNOT_INSTALL` | `"leave the room to install the new version"`: why `Updates::install` refuses | `update::tests::downloads_verifies_and_installs_without_a_room` |
| `Config` | The `update_configure` arguments: `dir`, `check` and `auto` (default `true`), `interval_hours` (default 24, at least 1), `last_check`, `notice_only` | `update::tests::checks_only_when_due_and_enabled` |
| `UpdateView` | The `update` event and `update_state` answer: the fields of "State" above | `update::tests::checks_only_when_due_and_enabled` |
| `Updates` | The updater, its download thread and the generation of the current download | every test in `update::tests` |
| `Updates::view()` | The current `UpdateView` | `update::tests::checks_only_when_due_and_enabled` |
| `Updates::configure(config, emit)` | Applies `Config`: deletes installed APKs, notes a newer cached one, switches to notice-only, disables when checking turns off | `update::tests::a_newer_downloaded_apk_is_offered_again_and_old_ones_go`, `update::tests::more::a_build_that_cannot_install_only_announces` |
| `Updates::check_with(manual, emit, fetch)` | Runs `fetch` when due and enabled (or manual) and not already checking; `true` if it ran | `update::tests::checks_only_when_due_and_enabled` |
| `Updates::check(manual, emit)` | `check_with` against GitHub releases | `update::tests::more::network_checks_stay_quiet_while_checking_is_off` |
| `Updates::check_extra_with(emit, fetch)` | The extra check of an older app: only enabled, with no known release and none in the last hour | `update::tests::more::extra_checks_are_rate_limited` |
| `Updates::check_extra(emit)` | `check_extra_with` against GitHub releases | `update::tests::more::network_checks_stay_quiet_while_checking_is_off` |
| `Updates::set_metered(on, emit)` / `Updates::set_auto(on, emit)` / `Updates::set_enabled(on, emit)` | Network data limit, "Update automatically", "Check for new versions" (off forgets) | `update::tests::a_metered_network_waits_unless_asked`, `update::tests::update_now_installs_when_the_download_ends`, `update::tests::checks_only_when_due_and_enabled` |
| `Updates::set_room_open(open, emit)` | Pauses or resumes the download; nothing when unchanged | `update::tests::downloads_verifies_and_installs_without_a_room` |
| `Updates::retry(emit)` | Retries a failed download and publishes the state | `update::tests::more::retry_publishes_the_state_and_leaves_an_idle_updater_idle` |
| `Updates::install()` | The ready APK's path, or `CANNOT_INSTALL` | `update::tests::downloads_verifies_and_installs_without_a_room` |
| `Updates::progress(generation, progress, emit)` / `Updates::paused(…)` / `Updates::finished(generation, result, emit)` | Reports of the download thread; publish only per percent point; a stale generation is ignored by the updater | `update::tests::downloads_verifies_and_installs_without_a_room`, `update::tests::a_release_without_the_apk_yet_is_quiet` |
| `gap_kind(gap)` | `("client_older" or "server_older", server protocol, client protocol)` | `update::tests::more::protocol_gaps_name_who_is_behind` |
| `DownloadError` | `Missing` (the release has no APK yet) or `Failed(reason)` | `update::tests::more::a_release_without_the_apk_is_missing_not_failed` |
| `download_apk(release, dir, control, progress)` | Downloads and verifies the release's APK into `dir`, reporting `Progress` | same test; `update::tests::downloads_verifies_and_installs_without_a_room` |
| `newest_apk(dir)` | The newest complete APK in `dir` newer than `CURRENT` | `update::tests::a_newer_downloaded_apk_is_offered_again_and_old_ones_go` |

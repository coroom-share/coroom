# coroom desktop: `update`

## overview

New versions on the desktop: each system's part around `coroom_session::update` (the GitHub
lookup, packages, download and the rules of when to download and restart, shared with Android).
Items carry no doc comments: documentation lives in this spec and in
[`update-zip.md`](update-zip.md) for the portable zip.

How each copy updates (`channel`):

- **Windows, portable zip**: downloads `coroom-X.Y.Z-windows-x64.zip` to the data folder
  (`updates/`, `downloads_dir`), checks its SHA-256 against the one GitHub publishes and extracts it
  next to the executable, in `.coroom-update/` (`zip::stage`), with every file flushed to disk
  before the version is recorded as prepared. On restart (or at the next start, before anything
  else) it swaps the files in (`zip::swap_in`); see the zip spec. A version that could not be
  installed is not downloaded again by itself (`blocked_install`).
- **Windows, MSIX**: only the notice (each version is signed with a new certificate).
- **Linux, Flatpak**: the Flatpak portal (`UpdateMonitor.Update`, with its progress) installs the
  new version from the installation's repository, and "Restart and update" opens it with `Spawn`
  and the latest-version flag. A Flatpak installed from a file, without a repository, only notifies.
- **Built by hand**: only the notice.

`COROOM_NO_UPDATE_CHECK` (`DISABLE_ENV`; any value except `0`) turns everything off, for packages
that update through their own channel (`disabled_by_env`). Settings offers the intervals
`INTERVAL_CHOICES`, in hours (a day, a week). `CURRENT` is this version.

`exe_dir()`: the folder of the running executable (`None` if the system does not say), where the
portable zip lives, its locks and its staging; test
`tests/update_worker.rs::the_executable_folder_holds_this_binary`.

## processes and locks (`locks`)

Several coroom processes at once (the window, `coroom host`, `coroom doctor`…) coordinate through
locked files (`flock` on Linux, `LockFileEx` on Windows, through `std::fs::File::try_lock`); the
system releases them only when the process dies.

| Lock | Where | Held |
|---|---|---|
| `INSTANCE` (`.coroom-instance.lock`) | executable folder | shared by each zip process while it runs; files change only with it exclusive (no other coroom from this folder open) |
| `INSTALL` (`.coroom-update.lock`) | executable folder | exclusive while a version is prepared or installed |
| `DOWNLOAD` (`download.lock`) | downloads folder | exclusive while downloading: one download at a time per data folder |
| `ROOM` (`room.lock`) | downloads folder | shared while a process has a room open; downloads of the others wait |

- `try_exclusive` / `try_shared`: the lock of `path` if nobody else (exclusive) has it;
  `wait_exclusive` retries until a deadline; `held_elsewhere` tells whether another process, or another
  open file of this one, holds it.
- `hold_instance` takes (or takes again) this copy's shared instance lock; `release_instance`
  drops it so the install can run when the window closes.
- `RoomGuard`: while it lives this process has a room open for the others (`coroom host` and
  `coroom join`); created only if the data folder is writable. `RoomGuard::hold` takes the shared
  `ROOM` lock in `downloads_dir` (none if it cannot be opened or locked: never an error). Test
  `tests/update_worker.rs::a_room_guard_keeps_downloads_from_locking_the_room` (in a child process
  with a temporary `COROOM_DATA_DIR`).
- At start the install lock is waited for at most `STARTUP_LOCK_WAIT` (5 s); a download checks every
  `ROOM_POLL` (2 s) whether another process opened a room.

## notes (`notes`)

- `failure_note`: a failure installing at start or at restart, shown in the app;
  `take_install_failure` returns it once and deletes it.
- `blocked_note` (`do-not-install.txt`): the version that could not be installed (first line) and
  why (the rest). `blocked_install` returns it while that version is newer than this one (it is not
  downloaded again by itself, `Updater::block`) and deletes a note about a version that is no
  longer newer. `block_install` writes it and records the failure to show it on return.
- `left_unfinished`: whether the last update was left half done (a prepared version newer than
  this one still waits next to the executable, a version is blocked, or a failure is noted). At
  start the app then checks for versions at once instead of waiting for the interval, so Settings
  and Home show the version and why it did not install, not "You have the latest version".
  `unfinished(staged, blocked, failed)` is the decision, without reading files.
- `windows_package::is_msix`: whether the process has a package identity (runs installed as
  MSIX). With a null buffer, `GetCurrentPackageFullName` only writes the needed length; with a
  package it answers that the buffer is too small. Safety: `docs/development/unsafe-desktop.md`.

## restart (`restart`)

- `request_restart` / `restart_requested`: "Restart and update" was asked; when the window
  closes, `finish_restart` opens the new version. The window is hidden as soon as the event loop
  ends, before the sessions close (up to a few seconds) and before the swap, so nobody sees a
  frozen blank window and forces it closed halfway.
- `finish_restart`: installs the prepared version (zip) and opens it, or asks the Flatpak portal.
  A failure is recorded to show it on return and this version opens again, so the user is never
  left without the app. Inside the sandbox a child would die with this process, so the reopen also
  goes through the portal.
- `restart_zip`: with the folder for this process alone, installs and opens the new version.
  `RestartError::Busy`: another coroom from this folder is open, the prepared version stays for
  next time; `RestartError::Failed { version, err }`: it could not be installed.
- `on_startup` (portable zip, before anything else): if no other coroom from this folder is open,
  it finishes (or undoes) a half-done swap, deletes the journal's `*.old` files and, if a newer
  version is prepared, installs it and opens it with the same arguments. Returns the new process's
  exit code when it opened it (this process must exit with it). Without installing, it still holds
  the shared instance lock, taken before releasing the install lock, so nobody changes the files
  while this process runs.
- `install_at_startup`: the start-up part with the folder for this process alone; true when the
  new version must be opened (the files are already its own and this process is the old one).

## worker (`worker`, `job`)

- `Report { generation, kind }`: what a download reports, with its generation
  (`Command::Download`). `ReportKind`: `Progress`, `Paused` (by the pause), `Held` (another coroom
  process has a room open), `Resumed` (it closed it), `Finished(result)`. `Report::apply` applies
  it to the `Updater` (another generation changes nothing) and returns the new commands.
- `Worker` runs the `Updater` commands that touch the network or the disk. Jobs run in order on a
  single thread (`coroom-new-version`): a download does not start until the previous one (already
  paused) releases its files, and a discard deletes before the next download starts. Reports from
  a replaced or discarded download are not sent, and late ones are ignored by generation. It keeps
  the generation of the last download (0 after a discard) and the `RoomGuard` for other processes.
  `Worker::execute(command, channel, report)` runs one `Command`: `Download` pauses the running
  one and queues the new download, `report` receiving its `Report`s while its generation is the
  latest; `Pause` pauses the running one; `Discard` pauses and forgets the generation and, for the
  portable zip, queues `discard_downloads`; `Restart` is `request_restart`. Test
  `tests/update_worker.rs::commands_without_a_download_report_nothing` (the download path needs the
  network and is not covered).
  `Worker::set_room_open` tells the other processes there is (or no longer is) a room in this app. A
  job whose thread died (a panic) starts a new thread.
- `discard_downloads`: deletes what was downloaded and prepared, if no other process uses it.
- `run_download`: a whole download, one at a time per data folder and paused while another coroom
  process has a room open. Another process already downloading is not an error: it looks again in
  an hour.

## opening things (`open`)

- `open_url`: opens an `https` link in the browser (other schemes are refused): the `OpenURI`
  portal on Linux (works inside Flatpak), with `xdg-open` as fallback; Explorer on Windows.
- `open_folder`: opens a folder in the file manager ("Open the folder" when it cannot update
  there).

## Flatpak (`flatpak`)

- Each portal call waits at most `CALL_TIMEOUT`; with no news from the portal for
  `STALL_TIMEOUT` the install is considered stuck (it can be retried).
- `without_repository`: whether the portal's failure says this installation has no repository to update
  from (a `.flatpak` file installed without one).
- `update`: installs the new version with the portal (blocking), `UpdateMonitor.Update` and its
  progress. A pause closes the monitor, which cancels the install; what was downloaded stays in the
  repository and the next run continues from there. A repository that does not have the new
  version yet (published after the GitHub release) is not an error.
- `spawn`: opens coroom again with the portal's `Spawn` (outside this sandbox, which closes with
  this process); the newest installed version when `latest`.

## tests

`update/tests.rs` and `tests/more.rs`: an example coroom folder (the executable, two DLLs and
licenses), the 2.1.0 version prepared in `dir/.coroom-update` as `stage` leaves it, a renamed
executable keeping its name, a user's `*.old` outside coroom's journal left alone, files the new
version does not bring left in place, every rename of a swap failing in turn (the folder ends as
before each time), a cut in the middle of a swap (a panic skips the rest and the undo) finished by
the next start from the journal, a prepared version that is no longer whole undone, a stale
`coroom.exe.old` in use, `check_writable`, and the cross-process locks (an exclusive lock excludes
another open file of the same process, as another process would be).

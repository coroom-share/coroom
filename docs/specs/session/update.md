# coroom-session: update, update::version, update::release, update::protocol, update::download, update::download::fetch, update::machine, update::machine::query, update::machine::events

## update

New application versions; the part shared by the desktop app and Android.

- Reads `latest.json`, which every release publishes on the project's GitHub Pages
  (`GET https://coroom-share.github.io/coroom/latest.json`, no token, no GitHub API and so no rate
  limit) ([`check`]), compares its version with the own one using SemVer 2.0 ([`Version`]) and reads
  its packages ([`Asset`]: name, link, size and SHA-256). Versions up to 1.3.0 ask the GitHub API
  instead, so the GitHub releases keep their names, assets and digests.
- Picks each platform's package by name ([`Package`]): `coroom-X.Y.Z-windows-x64.zip` and
  `coroom-X.Y.Z-android.apk`.
- Downloads it with progress, pause and resume ([`download`]) and checks its SHA-256.
- [`machine::Updater`] decides when to download, pause and restart: never with a room open.
- [`protocol_gap`] tells which side fell behind when the server rejects the protocol version.
- Without internet nothing is found and the app carries on: every error is an English text to show,
  and the check is retried on the next search (CLAUDE.md: never assume public internet).

| Item | Meaning |
|---|---|
| `REPOSITORY` | GitHub project, `owner/name` (`coroom-share/coroom`). |
| `PAGES_URL` | The project's GitHub Pages server, `https://coroom-share.github.io`. |
| `LATEST_PATH` | Path of `latest.json` on it, `/coroom/latest.json`. |
| `RELEASES_PAGE` | Releases page, used when there is no specific link. |
| `DOWNLOADS` | Prefix of accepted download links (the project's own releases). |
| `TIMEOUT` (private) | 20 s wait for the answer. |
| `unix_now()` | Seconds since 1970 (0 if the clock is before the epoch). |
| `due(last, now, hours)` | True when never checked, when `hours` (min 1) or more have passed, or when `last` is in the future (clock changed). |
| `check(current)` | Blocks up to `TIMEOUT` on a current-thread runtime. `Ok(None)` if `current` is the latest. Uses the regular `ApiClient` (HTTP/2 over TCP, `tcp_only`) with the system trust roots. Sends nothing about the user: only `User-Agent: coroom/X.Y.Z`. The answer goes to `read_answer`. Errors are `UpdateError`: `Network` (timeout, query, status), `Other` (runtime, trust roots, client, `latest.json` parsing). |
| `read_answer(current, status, body)` | 200 → `newer_than`, its error as `Other`; 404 (nothing published yet) → `Ok(None)`; other → `Network` ("GitHub Pages responded <status>"). |
| `user_agent(current)` | `coroom/X.Y.Z`. |

Re-exports at `update::`: `DownloadControl, Downloaded, download, part_name, sha256_file, verify_sha256`,
`Channel, Command, Failure, HomeNotice, NoticeOnly, Progress, Stage, Updater, Wait`,
`ProtocolGap, is_protocol_rejection, protocol_gap, protocol_gap_with`,
`Asset, FORMAT, Package, Release, newer_than, parse_sha256`, `Version`.

The format of `latest.json`: [`latest-json.md`](latest-json.md).

## update::version

`Version { major, minor, patch, pre: Vec<String> }`: SemVer `MAJOR.MINOR.PATCH[-PRE][+BUILD]`; build
metadata is ignored; `pre` is empty for a release (`beta.2` → `["beta", "2"]`).

- `Version::parse(text)`: accepts `1.2.3`, `v1.2.3`/`V1.2.3`, `1.2.3-rc.1`, `1.2.3+abc`. `None` if not
  SemVer: exactly three numeric parts, no leading zeros, pre-release identifiers non-empty and
  `[0-9A-Za-z-]`.
- `Display`: `X.Y.Z[-pre.joined.by.dots]`.
- `Ord`: SemVer 2.0 precedence (§11): numbers first; a pre-release sorts before its release; between
  identifiers, numeric ones by value and before alphanumeric ones (ASCII order); a longer pre-release
  list wins when all shared identifiers are equal. Example chain (§11.4): `1.0.0-alpha < -alpha.1 <
  -alpha.beta < -beta < -beta.2 < -beta.11 < -rc.1 < 1.0.0`.

## update::release

- `Package`: the self-installing packages, each with a fixed name in the release.
  `WindowsZip` (portable Windows zip, `coroom-X.Y.Z-windows-x64.zip`), `AndroidApk`
  (`coroom-X.Y.Z-android.apk`). `asset_name(version)` builds the name for `version` (`2.1.0`).
- `Asset { name, url, size, sha256: Option<[u8; 32]> }`: one package of a release; `url` always
  from the project's releases; `sha256` from `latest.json` (always present there; `None` only in
  hand-made assets, which `download` refuses).
- `Release { version, url, assets }`: a release newer than this version (`version` like `2.1.0`, `url`
  the release page with notes and packages).
  - `Release::new(version)`: a release with no packages (tests and screenshots); url
    `RELEASES_PAGE/tag/v<version>`.
  - `asset(package)`: that package of this version, if present.
- `FORMAT`: the `latest.json` format this version reads (1).
- `parse_sha256(hex)`: reads 64 hex digits; `None` otherwise.
- `newer_than(current, body)`: parses a `latest.json` body and returns its release if newer than
  `current`. Errors: invalid own version, invalid JSON or a missing field (named), a `format` other
  than `FORMAT`, a version that is not one, an invalid `sha256`. A `url` outside `RELEASES_PAGE` is
  replaced by `RELEASES_PAGE`. Security: only assets whose link starts with `DOWNLOADS` are kept;
  nothing is downloaded from anywhere else.

## update::protocol

- `ProtocolGap::{ClientOlder { server, client }, ServerOlder { server, client }}`: which side is
  behind. ClientOlder: this app must be updated. ServerOlder: the server admin must update it.
- `protocol_gap(server)`: compares the protocol the server reports (`GET /version`,
  `ServerProbe::protocol`) with `PROTOCOL_VERSION`; `None` when equal or when the server did not say (0).
- `protocol_gap_with(server, client)`: same with an explicit own protocol.
- `is_protocol_rejection(err)`: true for `TransportError::Rejected { code: ErrorCode::ProtocolVersion, .. }`
  (the signalling `Error` for a protocol version mismatch).

## update::download

Downloads one release package with pause, resume and SHA-256 check.

- The package is written to `<dir>/<name>.<short sha256>.part` (`part_name`) and, once the SHA-256
  matches the one `latest.json` publishes, renamed to `<dir>/<name>`.
- Pausing (`DownloadControl::pause`) cuts the connection and keeps the `.part`; the next download of
  the same package asks for the rest with `Range`; if the server ignores it (answers 200) it starts
  over. Since the `.part` name carries the SHA-256, a package re-uploaded with other content is never
  mixed with older bytes. The total size the server announces (`Content-Range` or `Content-Length`)
  must equal the size GitHub publishes.
- The folder belongs to downloads only: starting one deletes other versions' files (`coroom-*`);
  anything else stays.
- `RANGE_RETRIES` (private) = 1: how many times the package is requested again when the server
  refuses the requested range.

| Item | Meaning |
|---|---|
| `DownloadControl` | Pause flag (`AtomicBool`, release/acquire) plus a `tokio::sync::Notify`, usable from another thread. `new()`, `pause()` (sets the flag and wakes waiters), `is_paused()`, `async wait_paused()` (returns when paused, at once if already; for downloads done elsewhere, e.g. the Flatpak portal). |
| `Downloaded::Done(PathBuf)` | Complete and verified at that path. |
| `Downloaded::Paused { done, total }` | Paused with `done` of `total` bytes on disk. |
| `sha256_file(path)` | SHA-256 of a file, read in 256 KiB chunks. |
| `verify_sha256(path, expected, name)` | `Ok` if it matches; otherwise an error saying the SHA-256 of `name` does not match GitHub's and the download was discarded. |
| `part_name(asset, sha256)` | `<name>.<first 16 hex digits of the SHA-256>.part`. |
| `download(asset, dir, user_agent, control, progress)` | Blocking. Refuses when GitHub publishes no SHA-256 (nothing to check against) and package names containing `/`, `\` or starting with `.`. Creates `dir`, removes other versions, returns at once (reporting `(size, size)`) if the finished file is already there and verifies; a non-verifying one is deleted. Resumes a previous `.part` (one longer than the total restarts at 0), reports `progress(done, total)` every 1/1000 (at least 64 KiB), then checks size and SHA-256 and renames; mismatching parts are deleted. Failures are `UpdateError`: `Network` (GitHub unreachable, timeout, an HTTP status, a range not delivered), `Damaged` (no published SHA-256, bad name, wrong size or digest), `Disk` (creating, writing or renaming the file), `Other` (the runtime). |
| `UpdateError` | What the UI matches to explain a failed update: `Network`, `Damaged`, `Disk`, `Install` (the package could not be put in place: Flatpak or the zip staging), `Other`; each holds the detail, which is its `Display` (the log text, unchanged). |

Network errors: a timeout reads "GitHub did not respond in time"; others "could not download: <err>".

## update::download::fetch

Private single HTTP request of a download, on the caller's runtime.

- `Fetch::{Finished, Paused(done), RangeRefused}`; `RangeRefused` means the server did not serve the
  requested range (416, or a 206 starting elsewhere): start from zero.
- Pause handling: the `Notify` future is created and enabled **before** reading the pause flag, so a
  pause landing between the two is never lost. A pause before the request returns `Paused(from)`
  without touching the network.
- Status handling: 206 with `range.start == from` appends; 200 truncates and starts at 0; 206/416
  otherwise → `RangeRefused`; any other status → error. Announced size ≠ published size → error
  ("will retry later"). More bytes than published → error. The file is flushed and progress reported
  on finish or pause.

## update::machine

When a new version is downloaded, paused and installed. `Updater` does nothing by itself: it receives
what happens (the check found a version, a room opened or closed, the download progressed or
finished, the user asked to restart) and returns `Command`s the platform executes (download through
the Flatpak portal or HTTPS, pause, discard what was downloaded, restart). Rules, identical on desktop
and Android:

- Download only without a room open (own or someone else's, as host or guest, also while joining,
  and also a room of another coroom process on this machine), so the game keeps its bandwidth.
  Opening a room pauses the download; closing it resumes.
- On a metered network (Android) the automatic download waits for an unmetered one; a download
  requested by hand does proceed.
- Never restart with a room open or without the user asking. "Download and update" restarts when
  finished only if no room was opened meanwhile.
- With automatic updates off, or in a package that cannot update itself, only notify.
- A release that does not carry the package yet (uploaded after publishing) is not an error: look
  again in one hour (`Updater::recheck_hours`).
- A version that failed to install (`Updater::block`) is not downloaded again automatically; only
  with "Retry".
- Each download carries a generation (`Command::Download`); reports from an older one (already
  discarded or replaced) are ignored.

Types:

| Type | Variants / fields |
|---|---|
| `Channel` | How this copy updates: `Package(Package)` downloads and installs the release package (Windows zip, APK); `Flatpak` the Flatpak portal downloads and installs from the project's Flatpak repo; `Notice(NoticeOnly)` only notifies. |
| `NoticeOnly` | Why only notify: `Msix` (each version is signed with a new certificate and does not install over the old one); `Unpackaged` (built by hand, or a package without an update path). |
| `Progress { fraction: f32, total_bytes: Option<u64> }` | Download progress, fraction 0..1; size unknown with the Flatpak portal (percentage only). `bytes(done, total)` (fraction 0 when total is 0, clamped); `percent()` floored integer 0..100. |
| `Stage` | `Idle` (no new version, not checked yet, or package not uploaded yet), `Notice` (new version, notify only), `Downloading(Progress)`, `Paused(Progress)` (`waiting()` says why), `Ready` (downloaded; used on restart or next launch), `Failed(UpdateError)` (retried on next check), `InstallFailed(String)` (not retried automatically, only by "Retry"), `Unwritable(String)` (the app folder is not writable, e.g. under Program Files on Windows; holds the folder). |
| `Wait` | Why paused: `Room` (a room open here or in another coroom process), `Metered`. |
| `Failure` | Why a download did not finish: `Failed(UpdateError)` (network, GitHub or verification), `Unwritable(String)`, `Later` (release lacks the package, Flatpak repo lacks the version, or another coroom process is already downloading: silent, recheck in one hour), `Unsupported` (cannot self-update, e.g. a Flatpak installed from a file without a repo: notify only from now on). |
| `Command` | `Download { release, generation }` (download or continue and leave it ready), `Pause` (keep what was downloaded), `Discard` (stop and delete what was downloaded or prepared), `Restart` (close and open the new version). |
| `HomeNotice` | The Home screen banner: `None` (also while downloading: progress lives in About), `Available` (notify with "See the new version"), `Ready { can_restart }` (false with a room open), `Failed`, `InstallFailed`, `Unwritable`. |

`Updater` private state: channel, auto, room_open, `held` (another coroom process has a room open, as
reported by the running download), metered, release, stage, `restart_when_ready` ("Download and
update" pending), `manual` (the running download was requested by the user; ignores metered),
generation, `later` (last download answered `Failure::Later`), `blocked` (version that failed to
install, and why).

## update::machine::query

- `new(channel, auto)`; getters `channel`, `release`, `stage`, `room_open`, `auto`, `generation` (of
  the last requested download or discard), `restart_when_ready`, `blocked` (version, reason).
- `waiting()`: `None` unless paused; `Metered` only when metered, not manual and no room (own or held),
  else `Room`.
- `recheck_hours(interval)`: 1 after a `Later`, otherwise `interval` (min 1).
- `installs()`: auto on and channel not `Notice`.
- `can_restart()`: stage `Ready` and no room open.
- `block(version, reason)`: mark a version that failed to install.
- `home_notice()`: banner for the current state (`None` without a known release).

## update::machine::events

- Private: `same_release`, `must_wait` (room open, held, or metered and not manual), `start(from)`
  (pauses at `from` if it must wait, else bumps the generation and emits `Download`), `discard` (bumps
  the generation, clears `held`, emits `Discard`), `stop` (pause+discard while downloading or held,
  discard when paused/ready), `hold_on` (pause a running download; a held one is told to stop too),
  `go_on` (resume a pause when nothing makes it wait).
- `found(release)`: result of a check. `None`: keeps whatever is downloading, paused or ready (the
  release may be withdrawn briefly), otherwise clears. Same release already in progress, ready or
  install-failed: nothing. A different release replacing a ready or paused one: `Discard` first, then
  download the new one. Not installing: `Notice`. Blocked version: `InstallFailed(reason)`, only by hand.
- `set_auto(on)`: turning on starts from `Notice`/`Failed`/`Unwritable`; turning off stops, discards
  and goes to `Notice`.
- `disable()`: "Check for new versions" off: forget everything and stop.
- `set_room_open(open)`: opening cancels a pending "Download and update" restart and pauses; closing
  resumes.
- `set_metered(metered)`: only automatic downloads wait.

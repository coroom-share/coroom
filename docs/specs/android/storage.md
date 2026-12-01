# coroom-android: store, avatars and log

Part of [coroom-android](../android.md).

## store

Credentials and identity sealed with AES-256-GCM. The key comes from a random secret that the app
keeps encrypted with an Android Keystore key (which never leaves secure hardware) and hands over
decrypted at start (`init`). With it, the identity (`identity.sealed`) and each server's token
(`servers/<host>.sealed`) are sealed in the app's private directory, as the desktop does with the
portal secret in Flatpak. The last server used, without secrets, is in `servers/last`. Nothing is
in clear on disk: another secret does not open what was sealed.

| Item | What it does | Test |
|---|---|---|
| `SealedStore` | The `AccountStorage` of the app: a directory and the `SealKey` derived from the secret | `store::tests::credentials_and_identity_survive_a_restart_and_need_the_same_secret` |
| `SealedStore::new(dir, secret)` | Derives the key; error when the secret has fewer than 16 bytes or the derivation fails | same test; `store::tests::a_short_secret_is_rejected` |
| `SealedStore::dir()` | The directory it was given (`files_dir`), also the base of avatars and logs | `tests/app.rs::the_store_keeps_the_directory_it_was_given` |

## avatars

The avatars of the account, friends and room members, in a disk cache the interface reads with
`BitmapFactory.decodeFile`. Each is at `<data>/avatars/<user>-<version>.png`; the version is the
server's (`avatar_version`, part of the SHA-256 of the PNG it re-encodes). A file is checked when
read and one that does not match is deleted, so the cache never returns another image than the one
asked for. Only what is missing is downloaded, to a temporary file that is then renamed (a crash
half-way leaves no truncated file); a per-download suffix keeps two concurrent downloads of the
same avatar apart. Saving a version deletes the user's other versions.

`AvatarCache::in_data_dir(data_dir)` places the cache at `<data_dir>/avatars`;
`AvatarCache::path(user, version)` is where a version lives.
`AvatarCache::get_or_fetch(user, version, fetch)` returns the path of the cached PNG when present
and valid, or of the one `fetch` downloads; `Ok(None)` (and the user's cached files deleted) if the
user has no avatar. If the server already has another (it changed since the version arrived), that
one is saved and returned with its version: it is the image the user has now. Errors: the error of
`fetch`, a PNG over `AVATAR_MAX_BYTES`, or a failed save. The cache does not decode images. Tests:
`avatars::tests::a_cached_avatar_is_returned_without_downloading`,
`avatars::tests::a_new_version_removes_the_older_ones_of_that_user_only`,
`avatars::tests::without_an_avatar_the_cached_ones_go_and_the_answer_is_none`,
`avatars::tests::a_damaged_file_is_downloaded_again_and_a_changed_avatar_keeps_its_own_version`.

## log

On Android, to logcat with the tag `coroom`; on the development machine (tests), to standard
error. The level comes from `RUST_LOG` (`info` by default; logcat adds its own time).

Also, as on the desktop, to a file in the app's data directory (`<filesDir>/logs/coroom.log`),
always at `info` for Coroom (targets starting with `coroom`: `coroom_android::guest`,
`coroom_transport::quic`, `coroom::stats`…) and warnings for everything else, with an RFC 3339
time on each line. This is what the user shares from Settings ("Share log"): logcat cannot be read
from another app. At start the previous log moves to `coroom.1.log` (one run is kept); when the
current one passes `MAX_LOG_BYTES` it rotates the same way and continues in a new file (if it
cannot rotate, it continues in the same one: better long than lost). Shared logs are the existing,
non-empty ones, this run's first. If the file cannot be opened, logcat says so and logging goes on
without it. Panics are also logged (logcat truncates them and they would not reach the file).

| Item | What it does | Test |
|---|---|---|
| `MAX_LOG_BYTES` | 10 MiB: size at which the current log rotates | `log::tests::the_previous_run_is_kept_and_the_size_is_capped` (with a 64-byte limit) |
| `FILE_FILTER` | `"warn,coroom=info"`: the file's filter | `log::tests::the_file_filter_keeps_coroom_info_and_other_warnings` |
| `log_dir(data_dir)` / `log_path(data_dir)` | `<data_dir>/logs` and `<data_dir>/logs/coroom.log` | `log::tests::the_previous_run_is_kept_and_the_size_is_capped` |
| `files(data_dir)` | The current and previous logs that exist and are not empty, current first | same test; `app::tests::log_files_lists_the_written_logs_newest_first` |
| `LogFile` | The open log, its size so far and its limit, behind a mutex | `log::tests::the_previous_run_is_kept_and_the_size_is_capped` |
| `LogFile::create(path, max)` | Creates the directory, moves an existing log to `coroom.1.log` and opens an empty one; I/O errors | same test |
| `LogWriter` | The `MakeWriter` writer of a `LogFile`: each write is one line, rotating first when it would pass the limit | same test |
| `Logcat` / `Line` | Android only: the `MakeWriter` for logcat and its line buffer, written with the level's priority and tag `coroom` when dropped (NUL becomes a space) | none: compiled only for Android |

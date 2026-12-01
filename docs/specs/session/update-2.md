# coroom-session: update::machine::reports, account, account::storage, account::client, account::sign, account::social, account::invite

## update::machine::reports

- `progress`, `paused`, `held`, `resumed(generation)`: reports from the running download; ignored for
  another generation. A late progress report does not leave the paused state. `held` turns a running
  download into `Paused` because another process has a room open; `resumed` continues it.
- `finished(generation, result)`: ignored for another generation or when not downloading/paused
  (already disabled, discarded or replaced). `Ok` → `Ready`, plus `Restart` when "Download and update"
  was pending and no room is open. `Later` → `Idle`, forget the release, recheck soon. `Unsupported` →
  channel becomes `Notice(Unpackaged)`.
- `retry()`: "Retry" after `Failed`/`InstallFailed`/`Unwritable`, manual download.
- `restart()`: "Restart and update": `Restart` only when ready and no room is open.
- `update_now()`: "Update and restart" / "Download and update" from the version-mismatch notice. Without
  auto-update the notice only links to the release page, so nothing; nothing with a room open. Ready →
  restart; downloading → mark restart and manual; paused → same and continue unless held by another
  process's room (it resumes by itself); otherwise start a manual download that restarts when done.

## account

Accounts: each server's session and the calls to its API (sign in with password or invitation code,
resume the saved session, friends, devices, invite to a room, avatars, and checking a server against
its certificate fingerprint), with nothing platform-specific: used by the desktop app and Android.

- **Storage**: where each server's credentials, the last server and the device identity live is up
  to the app implementing `AccountStorage` (desktop: keyring, a portal-sealed file or the data
  directory; Android: a file encrypted with an Android Keystore key). This module stores a JSON of the
  `Credentials` per host there.
- API calls run on one process-wide `tokio` runtime (`runtime`) with one client per session
  (`Session::api`) that reuses its HTTP/3 connection across requests: opening Friends or Account does
  not pay the handshake again. Storage is read and written outside the runtime (the Linux keyring
  blocks).
- Nothing prompts on the console: the user interface of each app asks for username, password and
  device name.

| Item | Meaning |
|---|---|
| `Zeroizing` | Re-export of `zeroize::Zeroizing` (storage returns secrets in it). |
| `Credentials { server, username, display_name, user_id, token, expires_at, trust_fingerprint, tcp_port }` | What is stored per server: URL (`https://host[:port]`), user, display name, id, session token, expiry (Unix seconds), pinned self-signed certificate fingerprint if set at sign-in, TCP port of the HTTP/2 fallback when not the URL's. The last two default to `None` when missing in JSON. |
| `ServerOptions { server, trust_fingerprint, tcp_port }` | Which server and how to trust it: URL (default: last), fingerprint (default: the stored one), HTTP/2 TCP port. |
| `Session { credentials, trust }` | A signed-in server, ready for the API and signalling. |

## account::storage

`AccountStorage`: required methods
- `load_secret(host)`: stored text for `host` (lowercase, no port); `Ok(None)` if none.
- `save_secret(host, secret)`: save or replace; returns where it went, for the user.
- `delete_secret(host)`: delete (missing is not an error).
- `last_server()`: last server signed into (no secrets).
- `set_last_server(url)`: remember it (recovered on app start); failure is ignored.
- `load_identity()`: load or create the device identity; also returns where it lives.

Provided methods
- `load(url)`: parse stored credentials; damaged JSON → error asking to sign in again.
- `save(credentials)`: store and mark as last server; returns where.
- `delete(url)`.
- `server(Some(url))` → trimmed, without trailing `/`; `server(None)` → last server or an error
  asking for `--server URL`.

`server_host(url)`: lowercase host of a server URL (names its credential).

## account::client

- `normalize_fingerprint(text)`: SHA-256 hex, accepting `:` separators and uppercase; error unless 64
  hex characters.
- `trust_for(fingerprint)`: pinned fingerprint or system roots.
- `runtime()`: the API runtime, the same for the whole process (multi-thread, 1 worker, thread
  `coroom-api`): a client's HTTP/3 connection lives on the runtime where it was opened, so it stays
  open between requests. Creation error is cached.
- Client cache: key `(server, token, pinned fingerprint, tcp_port)` → `Arc<ApiClient>`. Storing a
  client drops the others of its server; signing out forgets the server's client (its token is no
  longer valid).
- `api_error(err)`: user text for an API error: the server's message if it answered, otherwise
  "could not talk to the server: <err>".

## account::error

`AccountError` (what the UI matches; `Display` is for the log): `Unreachable(detail)` (I/O,
connect, connection, timeout, closed, unreachable), `Certificate(detail)` (TLS), `InvalidAddress(detail)`
(URL), `Credentials` (`invalid_credentials`, `unauthorized`), `TooManyAttempts`
(`too_many_attempts`, `too_many_requests`), `NameTaken` (`username_taken`), `Invitation`
(`invalid_invitation`, `invitations_disabled`), `Server("code: message")` (any other answer or
transport error), `Local(detail)` (credential store, identity, runtime). `From<TransportError>`,
`From<String>` (→ `Local`). Returned by `sign_in`, `resume`, `probe_server` and `list_friends`.
- `Session::api()`: the API client with the token, shared by all requests of this session (with its
  connection already open); use it with `runtime()`.

## account::sign

- `session(storage, options)`: loads the saved session; options' fingerprint and TCP port override
  the stored ones. Not signed in → error pointing to `coroom login --server <server>`.
- `logout(storage, options)`: revokes the token on the server and deletes the credentials. Text:
  "Signed out of <server>." or, when the server did not confirm, "Credentials for <server> deleted
  (the server did not confirm the sign-out)."
- `SignedIn { credentials, device, fingerprint, place, saved, avatar }`: result of `sign_in`: stored
  credentials, device name, device identity fingerprint, where the identity is, where the
  credentials were saved, account avatar version (`None`: none).
- `sign_in(storage, options, username, password, device, invitation)` → `AccountError` on failure: signs in without asking
  anything (the UI already asked). With `invitation = Some((code, display_name))` the account is
  created first; links this device as `device` and saves the credentials. The client reuses its
  HTTP/3 connection for all calls and is kept for the session afterwards.
- `resume(storage, options)` → `AccountError` on failure: the saved session verified with the server (`GET /me`): device name and
  device identity fingerprint.

## account::social

- `list_friends` and `devices` (`AccountError` on failure), `usage` (relay usage this month).
- `request_friend(name)` → `FriendChange::Befriended(display name)` (auto-accepted) or
  `Requested(display name)`; `accept_request(id)` → `Befriended`; `decline_request(id)` (decline or
  withdraw) → `Withdrawn`; `remove_friend(user)` → `Removed`. Failures are `FriendError`:
  `NoSuchUser` (`user_not_found`), `NoSuchRequest` (`not_found`), `NotFriends` (`not_friends`),
  `Account(AccountError)` for the rest. Both `Display` in English (for the log and the Android
  bridge, with `From<…> for String`). Test: `tests/account_errors.rs::friend_errors_keep_their_kind`.
- `devices` and `revoke_device(id)` → `AccountError` on failure; signing out a device that is no
  longer on the account (`device_not_found`) counts as done.
- `AvatarChangeError::{TooManyChanges, Other(String)}`: `TooManyChanges` is the server's per-minute
  avatar change limit (`too_many_requests`), each app explains it with its own text; `Other` carries
  the `api_error` text. `From<TransportError>`.
- `upload_avatar(session, png)`: upload the app-prepared PNG; returns the version the server gave.
- `remove_avatar(session)`.
- `download_avatars(session, users, each)`: downloads every user's avatar over the same connection and
  hands it to `each` (`Ok(None)`: no avatar).
- `probe_server(url, tcp_port)`: checks a server without credentials (`ApiClient::probe`);
  `AccountError` on failure.
- `friend_id(session, name)`: friend's id by username (case-insensitive); otherwise
  `"<name>" is not your friend (`coroom friends add <name>`)`.

## account::invite

`invite(storage, options, name, code)`: invites an online friend to your room `code` (uppercased)
from a separate signalling session (the room must be yours). Opens its own endpoint and
`SignalClient`, sends `SignalMessage::Invite`; the server only answers on failure, so it waits up to
2 s per event for a `SignalMessage::Error` (e.g. `UserOffline`, `NotFriend`) and returns its message
as the error; otherwise "Invitation to room <code> sent to <name>."

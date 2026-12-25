# coroom-session

## overview

coroom sessions: host and guest.

- Defines the `Session` trait, the state machine that orchestrates capture, codec, audio, input and
  transport (`docs/development/architecture.md` §5). A room has one host and N guests; each guest has its own
  `Permissions` (gamepad, keyboard and mouse, or view only) that the host approves, pauses or
  revokes. The session layer also drives rate control and the shared clock used for the per-stage
  timestamps.
- The local session (`LocalSession`, over `loopback::LoopbackPipeline`) and the remote one
  (`remote::RemoteSession`) implement this trait. Per-stage timestamps and their summary live in
  `latency`.
- `account` holds the account logic shared by the apps (per-server session and its API calls), with
  the credential store behind `account::AccountStorage`, implemented by each platform.
- `readiness` checks, without a room, whether this computer can share and join
  (session/readiness.md); `remote::Trouble` is what goes wrong inside a room.
- `update` looks for new versions in the GitHub releases, downloads and verifies the packages and
  decides when to download and restart (never with a room open).
- Re-exports `coroom_audio`, `coroom_capture`, `coroom_codec`, `coroom_input` and
  `coroom_transport` as `audio`, `capture`, `codec`, `input` and `transport` so the apps in `apps/`
  do not depend on them directly.
- `lib.rs` keeps `#![allow(missing_docs)]`: documentation lives in the specs.

Layout: `lib.rs` declares the public modules and re-exports the root types, which live in private
modules `state` (`Role`, `SessionState`, `Permissions`, `Session`), `error` (`SessionError`) and
`local` (`LocalSession`). Public paths are unchanged (`coroom_session::Role`, ...).

## state (crate root types)

| Item | Description |
|---|---|
| `GuestId` | Re-export of `coroom_input::GuestId`: a guest's id inside the room (the same one input injection uses). |
| `Role` | Local peer's role. `Host`: shares its screen and receives input. `Guest`: sees the host's screen and sends input. |
| `SessionState` | `Idle` (created, not connected), `Connecting` (negotiating, direct or via relay), `Active` (media flowing), `Paused` (host paused input of all guests), `Closed` (finished; cannot resume). |
| `SessionState::can_transition_to(next)` | Allowed: `Idle→Connecting`, `Connecting→Active`, `Active→Paused`, `Paused→Active`, and any non-closed state `→Closed`. |
| `Permissions` | A guest's permissions, applied by the host before injecting its input. Fields: `keyboard_mouse`; `gamepad_slot: Option<u8>` (from 1, at most `COROOM_MAX_GAMEPADS`); `voice`; `gamepad_raw` (the pad goes as-is, with its identity and buttons, when possible; otherwise converted to Xbox 360). |
| `Permissions::VIEW_ONLY` | No input and no voice (with `gamepad_raw: true` ready for when a slot is given). What a guest enters with when the room asks guests to join muted. Also `Default`. |
| `Permissions::on_entry(muted)` | What a guest enters with: view and talk, unless the room asks guests to join muted; then view only, and the host gives voice to whomever it wants. |
| `Session` (trait, `Send`) | Session seen from the local peer; `Send` because the network task drives it while the UI queries it. `role`, `state`, `start` (begin connecting), `set_paused` (pause/resume all guests' input, host only), `set_permissions(guest, permissions)` (host only), `kick(guest)` (host only), `close`. |

## error

`SessionError` (`Debug, Clone, PartialEq, Eq`, `std::error::Error`):

| Variant | Meaning | `Display` |
|---|---|---|
| `InvalidTransition { from, to }` | Invalid state transition | `invalid session transition: {from:?} → {to:?}` |
| `HostOnly` | Only the host may do it | `only the host can do this` |
| `GuestOnly` | Only a guest may do it | `only a guest can do this` |
| `UnknownGuest(GuestId)` | Guest not in the room | `guest {id} is not in the room` |
| `Media(String)` | Media pipeline failed to start or stopped with an error | `media error: {what}` |
| `Network(String)` | Network failure: server, signaling or peer connection | `network error: {what}` |
| `Rejected(String)` | Server rejected the request (token, missing or full room…); the text is the server's | `the server rejected it: {what}` |
| `Crypto(String)` | Room cryptography failed (MLS, SFrame or HPKE) | `encryption error: {what}` |
| `Removed` | The host kicked us | `the host removed you from the room` |
| `RoomClosed` | The host closed the room | `the host closed the room` |
| `InvalidPermissions(String)` | Permissions that cannot be granted (slot out of range or taken) | `invalid permissions: {what}` |
| `Chat(ChatError)` | Chat message not sent; `ChatError` says why (session/guest.md, `remote::chat::error`) | the `ChatError` text |
| `Join(JoinFailure)` | Joining failed: no room, full, server not answering, server identity changed; kind `Rejected` for the first two, `Network` for the rest | `could not join: {why}` |

`kind()` → `ErrorKind`: what the UI matches to pick a translated sentence; `Display` stays for the
log. `Network`, `Rejected`, `Media`, `Encryption` (`Crypto`), `Removed`, `RoomClosed`, `Chat`, and
`Internal` for the rest (`InvalidTransition`, `HostOnly`, `GuestOnly`, `UnknownGuest`,
`InvalidPermissions`: a program error, never the user's doing).

## local

`LocalSession`: host session without network: the local pipeline behind the `Session` trait.

- `new(capturer, encoder, decoder, sink, ledger, config)`: prepares a local session with its parts;
  starts nothing until `Session::start`.
- `start` goes through `Connecting` and reaches `Active` when the pipeline starts. If the parts
  were already used, or `LoopbackPipeline::start` fails, the state becomes `Closed` and it returns
  `SessionError::Media` (`the pipeline was already used` / the pipeline error text).
- `set_paused` only changes state (no guests, so no input to pause).
- `set_permissions` / `kick` always return `SessionError::UnknownGuest` (no guests).
- `close` stops the pipeline, keeps the final summary and leaves the session `Closed`.
- `ledger()` the session's timestamp ledger; `pipeline()` the running pipeline while not closed;
  `summary()` the final summary, available after `close`.

## build.rs

Development `rpath` to the FFmpeg libraries for this package's binaries and tests (the link
arguments of `coroom-codec` are not inherited). If FFmpeg is missing, `coroom-codec`'s `build.rs`
gives the error. Includes `../codec/build/ffmpeg_dirs.rs`.

## Cargo.toml

- Features `mediacodec` and `aaudio`: the Android guest (`apps/android`): MediaCodec and AAudio. The
  platform-independent part also builds (and is tested) on desktop.
- `serde_json`: the per-server credentials (`account`), in JSON. `sha2`: SHA-256 of a new version's
  packages (`update`), in chunks. `zeroize`: the credential text the app store hands over
  (`account::AccountStorage`).
- FFmpeg (`coroom-codec` feature `ffmpeg`) on desktop; Android has no FFmpeg and decodes with
  MediaCodec (`mediacodec`).

## Modules

- [core](session/core.md): `latency`, `lobby`
- [core-2](session/core-2.md): `preview`, `stats`
- [remote](session/remote.md): `remote`, `remote::limits`, `remote::quality`, `remote::config`, `remote::event`, `remote::event::display`, `remote::status`, `remote::video`, `remote::command`, `remote::core_state`, `remote::core_state::ops`, `remote::network`, `remote::host_control`, `remote::session`
- [remote-2](session/remote-2.md): `remote::session::access`, `remote::session::host_ops`, `remote::session::messaging`, `remote::session::lifecycle`, `remote::wire`, `remote::negotiate`, `remote::negotiate::convert`, `remote::negotiate::capabilities`
- [host](session/host.md): `remote::host`, `remote::host::gate`, `remote::host::links`, `remote::host::start`, `remote::host::sound`, `remote::host::voice`, `remote::host::send`, `remote::host::ctx`, `remote::host::video`
- [host-2](session/host-2.md): `remote::host::attach`, `remote::host::members`, `remote::host::chat`, `remote::host::connect`, `remote::host::probe`, `remote::host::control`, `remote::host::codec`, `remote::host::encoder`, `remote::host::keyframe`, `remote::host::cursor`, `remote::host::rate`, `remote::host::room`, `remote::host::room_signal`, `remote::host::room_join`, `remote::host::room_leave`, `remote::host::commands`
- [host-3](session/host-3.md): `remote::host::setup`, `remote::host::run`, `remote::host::main_loop`, `remote::host::stall`, `remote::host::tests`
- [guest](session/guest.md): `remote::chat`, `remote::chat::text`, `remote::chat::rate`, `remote::chat::wire`, `remote::chat::state`, `remote::chat::events`, `remote::guest`, `remote::guest::audio`, `remote::guest::lifecycle`, `remote::guest::join`, `remote::guest::run`
- [chat-images](session/chat-images.md): `remote::chat::image`, `remote::chat::image::pace`, `remote::host::blob`, `remote::host::chat_image`, `remote::guest::images`, `remote::guest::upload`, `remote::session::images`
- [guest-2](session/guest-2.md): `remote::guest::room`, `remote::guest::receive`, `remote::guest::control`, `remote::guest::cursor`, `remote::guest::watch`, `remote::guest::media`
- [audio](session/audio.md): `remote::audio`, `remote::audio::error`, `remote::audio::config`, `remote::audio::slots`, `remote::audio::control`, `remote::audio::switch`
- [audio-2](session/audio-2.md): `remote::audio::sealer`, `remote::audio::capture`, `remote::audio::voice`, `remote::audio::stream`, `remote::audio::links`, `remote::audio::playout`, `remote::audio::marks`, `remote::audio::housekeeper`, `remote::audio::play`, `remote::audio::output`, `remote::audio::reader`, `remote::audio tests`
- [input](session/input.md): `remote::input`, `remote::input::host`, `remote::input::readers`, `remote::input::pad`, `remote::input::state`, `remote::input::worker`, `remote::input::pause`
- [input-2](session/input-2.md): `remote::input::packet`, `remote::input::permissions`, `remote::input::pads`, `remote::input::mode`, `remote::input::publish`, `remote::input::guest`, `remote::input::link`, `remote::input::tests`
- [loopback](session/loopback.md): `loopback`, `loopback::config`, `loopback::frames`, `loopback::sink`, `loopback::shared`, `loopback::shared::slots`, `loopback::channels`, `loopback::transfer`
- [loopback-2](session/loopback-2.md): `loopback::encode_control`, `loopback::encode`, `loopback::encode::support`, `loopback::decode`, `loopback::decode::health`, `loopback::decode_control`, `loopback::pipeline`, `loopback::capture`, `loopback::present`
- [tests](session/tests.md): `Tests`, `tests::fuzz_seeds`
- [update](session/update.md): `update`, `update::version`, `update::release`, `update::protocol`, `update::download`, `update::download::fetch`, `update::machine`, `update::machine::query`, `update::machine::events`
- [update-2](session/update-2.md): `update::machine::reports`, `account`, `account::storage`, `account::client`, `account::sign`, `account::social`, `account::invite`

# coroom desktop: the UI backend (`ui::backend`)

## overview

What the UI does not do on its own thread: the server API, the keyring, remote sessions, the lobby
(invitations and presence), diagnostics and audio devices. `Backend::execute` receives each
`Effect` from `App::update` and performs it on its own thread (the Linux keyring and
`RemoteSession::start`/`close` block and must not run inside a `tokio` runtime), returning the
result through `notify` (`Notify`, callable from any thread) as `Message::Event`. Sessions send
their events (a thread forwards them) and their state every 250–500 ms (`GUEST_STATS_PERIOD`,
`HOST_STATUS_PERIOD`; another thread asks), so the window never waits for the network. Items carry
no doc comments: documentation lives in this spec.

| File | Holds |
|---|---|
| `backend.rs` | `Backend` (its notify, the guest run, local probe, lobby, HDR display, the window's compositor, the settings save in progress, the mic test), `GuestControls`, `new`, `feed`, `spawn`, audio controls, `update_room` |
| `lifecycle.rs`, `support.rs` | `save_settings`, `shutdown`; `video_support` (what this computer does with 4:4:4 and HDR; probes the codecs the first time and logs once what the image check dropped) |
| `execute*.rs` | `execute` split by effect family: account, friends, devices, avatars and lobby; the open room (host, voice, hand-over, devices); the guest; system (settings, diagnostics, mic test, versions, links, share options, video support) |
| `host.rs`, `join.rs` | starting the host room; joining, the local probe, finishing it |
| `session.rs` | the running session: lobby start and stop, source switch, preview visibility, video changes, chat |
| `pictures.rs` | `picture(job)`: the `PictureJob`s of the chat images: the clipboard, the file chooser and the save dialog (`crate::clip`, each on a thread with its own runtime; a paste waits at most `PASTE_WAIT`, 2 s), preparing, sending, decoding and playing; `notify()`: the way back, for the window's own jobs |
| `jobs.rs` | event forwarding, stats, jobs on their own threads, desktop notifications |
| `live.rs` | `Live`, detached closes and the exit wait |
| `mic.rs` | the microphone test and its level meter |
| `options.rs` | `StartGate`, option builders (account, network, share, join) |
| `restore.rs` | session restore, the lobby loop, video requests and small conversions |
| `failures.rs` | `failed(err)`, `session_failed(err)`: what a failed action shows |

## threads and jobs

- `spawn` runs a job on its own named thread (`coroom-<name>`); `spawn_or` also calls `on_panic`
  with a sentence when it panics (the room or the guest session: `backend-failure-internal` with the task; the panic text goes to the log), so the screen never keeps waiting, and
  returns the thread for whoever must wait for it.
- Failed actions never put raw error text on screen: `failed(err)` logs it and shows the generic
  `error-unknown` sentence (settings save, forgetting credentials, saving screen
  permissions, opening a folder); `session_failed(err)` shows the sentence of the `SessionError`
  kind (`remote::session_text`: permissions, kick, pause, invite, app audio, clearing the chat);
  hand-over failures, the system picker and the target list use the room and capture sentences
  (`RoomError::user_text`); a failed link, test, task start, join request or update check name
  what failed and point to the log or give the update kind's sentence. A room without relay shows
  the sentence of its `RelayProblem` (`remote::relay_text`: no relay on the server, quota used up,
  or, naming the log, a relay that could not be used or stopped forwarding) on the guest toast, the
  host room and the diagnostics. A guest controller the host could not create says so without the
  host's raw reason; the session logs that reason when the status arrives. A session warning toasts the
  sentence of its `SessionWarning` (`remote::warning_text`, `warnings.ftl`; short sentences without paths).
  Why a controller goes
  converted is a `PadNote`: the guest's notice and the host's row each give their own sentence
  (`remote::guest_pad_note`, `remote::host_pad_note`; the host's own failures in a short sentence).
- `save_settings` writes in the background (settings also change mid-session: a video setting, a
  known peer) except with `blocking`, used on the closing paths since the process ends right after.
  Two saves never overlap: the previous one is awaited first (so nobody writes the same temporary
  file twice) and on close.
- `update_room`: while a room is open, other coroom processes' new-version downloads wait.
- `forward_events` forwards a session's events until the end and logs them; it returns the
  reason when it ended by an error: the session's or, when it says none, the pipeline's (a failing
  encoder or capture), so the UI never says "You stopped sharing" for a failure.
- `lobby_event`: account events that arrive through a room's signaling (friends' presence and
  activity, join requests, invitations) are passed on like the lobby's; the server does not keep
  invitations, so one arriving with a room open is only seen through here.
- Desktop notifications (`desktop_notification(id, title, body)`): chat messages (`ChatNotify`,
  id `chat`) and host room failures that last over 3 s (`RoomNotify`, id `room`, title "Coroom").
  On Linux through the notifications portal (GNOME and KDE style them, also in Flatpak); each id
  is always the same notification, so a burst does not stack. On Windows none yet: WinRT
  toasts need a registered AppUserModelID (a Start menu shortcut or a registry key) for the loose
  executable and another path for MSIX; until decided, only the log.

## rooms

- Opening a room waits at most `HOST_START_TIMEOUT` (20 s) for it to reach the server; then it
  warns and returns to the lobby, and a late start closes by itself (`StartGate`: the start or the
  deadline, whichever comes first, decides; a start after the deadline no longer counts and a
  timely one leaves no warning). The deadline only counts once the capture is chosen (the system
  dialog does not count).
- With nothing shared yet (voice only, or a room handed over by another host) the window asks no
  game audio; the capture that sharing would use is opened anyway (not sent until then) and chosen
  on the room's thread, since it looks at what is playing.
- The host preview is painted inside the page (a box between opaque cards), so it does not go
  through the compositor (which puts video under the whole UI and would hide it): its I420 frames
  are uploaded as the widget's own layer.
- `switch_source`: the new capture starts on its thread (on Linux the portal may ask) and the
  session adopts it; if it does not start, the previous one continues. `set_preview_visible` tells
  the session whether the preview is visible. `set_video` (`VideoRequest`) applies codec, encoder,
  maximum resolution and fps from the settings: it renegotiates with the guests and reopens the
  encoder with an intra (the encoder probe is cached, so nothing is opened to decide).
- Hand-over: the host sends every guest to the new host's room and waits for them to leave (each
  leaves on receiving the notice) for at most `HANDOVER_WAIT` (10 s), which only matters for a
  guest whose link is dead; with everyone out it closes at once.
- Switching microphone or output in an open room opens the device on a separate thread (it can
  take seconds when it fails), waits for the room to adopt it and reports whether it is used.
- Chat: messages go out of the UI thread; what the session refuses returns as `Event::ChatFailed`
  with the `ChatError` sentence (`remote::chat_text`; the raw error goes to the log); a message is
  shown when the host distributes it. Friend actions return `account::friend_change_text` or
  `account::friend_text` as `Event::FriendChanged`.
- A session that ended by itself leaves its slot only if it is still the current one, so the next
  room never trips on it and never removes its replacement; the previous one is closed separately,
  never under the lock (closing waits for its threads).

## lobby

With the account open and no session, the lobby listens to invitations, presence and activity (so
friends see you online) and sends what arrives through its inbox (asking to join a friend's room).
If the signaling drops it retries; meanwhile what is queued is dropped with a warning. Starting it
again for the same server keeps it (closing and reopening would show you offline for a moment). A
join request's error is its answer (the server's text).

## exit

`Live` counts a value until it is fully released, so the app's exit waits for it
(`wait_live_released`): a session is released on whichever thread holds its last reference, and
with it its decoder and the Vulkan device it shares with the window; exiting earlier races
`vkDestroyDevice` with the driver's destructors (SIGSEGV on exit). `close_detached` closes a session
on a separate thread (closing waits for its threads and may hang), never under a lock nor on the
window thread; `close_within` waits for a job at most a given time. `shutdown` closes everything,
waits for the sessions (`SHUTDOWN_WAIT`) and returns the guest's summary and reason.

## microphone test (`mic`)

`mic_level`: a frame's RMS on a −60 dBFS (0) to 0 dBFS (1) scale, the one desktop voice meters
use. `run_mic_test` reads the microphone, processes it as a room does (a `VoiceProcessor` with the
chosen noise quality, gain control and no echo cancellation, without what the system already
applies) and then applies the own volume (read on every frame, so the slider changes it live),
reports the level every `MIC_LEVEL_PERIOD` (50 ms) and, if asked, plays it on the output, until
stopped or failing. A new request with the same devices only changes the volume and the noise
quality: `load_mic_test_noise` loads the new `NoiseStage` off the audio thread and the test adopts
it if it is still the one asked for.

## public helpers

Tests are under `ui::backend::tests`.

| Item | What it does | Test |
|---|---|---|
| `account_options` | `AccountOptions` for a saved server: its URL, pinned fingerprint and TCP port, `COROOM_DATA_DIR` if set | `runs::options_come_from_the_server_and_the_settings` |
| `join_options` | `JoinOptions` for a code from the settings: network (local port 0 means any), decoder choice, voice and push-to-talk key, devices, 4:4:4 and HDR | same |
| `Backend::guest_controls` | the running guest session's controls (input, audio), `None` without one | `runs::a_fresh_backend_has_no_guest_nor_probe` |
| `Backend::set_hdr_display` | records whether the window presents HDR, offered to the host and guest sessions | same |
| `Backend::start_probe` | starts the local `coroom probe` pipeline into a new feed, reports `GuestStarted` and `GuestStats` every `GUEST_STATS_PERIOD`; a failed start closes the feed and reports the error | `runs::a_local_probe_starts_and_finishes_with_its_summary` |
| `Backend::finish_probe` | stops the local pipeline and returns its summary and failure; `None` if none runs | same |
| `Backend::start_join` | joins a room by code in a job (cancellable), reporting `GuestStarted` and, at the end, `GuestEnded` with the kind of end | none: it needs a server and a window; the guest session it wraps is driven end to end by `tests/input/latency.rs::f_input_latency_on_localhost_is_under_5_ms_at_p95` |

## tests

`backend/tests.rs` and `tests/runs.rs`: a panicking job reports itself with the task, never the
panic text; `backend/failures.rs`: raw errors become the generic sentence, session
errors their kind's; the start deadline (a late start is dropped,
a timely one leaves no notice); `close_within`; a session that ends by itself leaves its slot
without taking its replacement; the exit waits for `Live` values and returns on its deadline.

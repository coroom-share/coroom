# coroom-android: app

Part of [coroom-android](../android.md). The state of the logic while the process lives: the
sealed store, the waiting room and the event queue toward the interface.

## Calls

Operations: `resume`, `sign_in`, `logout`, `probe_server`; `friends`, `request_friend`,
`accept_request`, `decline_request`, `remove_friend`, `avatar`; `lobby_start`, `lobby_stop`,
`ask_to_join`; `set_route`, `set_roots`, `set_decoders`, `set_touch_config`, `set_touch_mode` (`trackpad` or
`direct`), `set_game_volume`, `set_mic_muted`, `set_video_paused`,
`pads`, `guest_readiness`; `join`, `leave`, `send_chat`, `retry_image`, `remove_image`, `fetch_image`, `stats`,
`log_files`; `update_configure`, `update_check`, `update_set_metered`, `update_set_check`, `update_set_auto`, `update_retry`, `update_now`,
`update_install`, `update_state`.

`App::call(method, args)` runs an operation with JSON arguments and returns `{"ok": …}` or
`{"error": sentence}` ([sentence.md](sentence.md)); the raw cause goes only to the log. Friend
requests answer with a sentence too (`friend_requested`…). Errors the interface must recognise
also carry a stable `code`:

| `code` | When |
|---|---|
| `not_signed_in` | `resume` with no saved session: the interface opens the Server screen |
| `image_undecoded` | `add_image` with a picture Rust does not decode: the interface decodes it with the platform and calls `add_pixels` |

Operations that touch the network block: the interface calls them off its main thread. Rules the
calls follow:
- Without a signed-in session there is no server to go to; without a waiting room no entry request
  can be sent; without an account there is nowhere to download from. A file already in the cache is
  answered without the network.
- The server of an operation is `null` for the last one used. A server name is taken from an
  address without port (also after a bracketed IPv6): `https://coroom.example.com:4433` →
  `coroom.example.com`.
- Shared logs ("Share log" in Settings) are listed with this run's first.
- The network changing to metered (or back) is forwarded to the updater; the ready APK's path goes
  to the system installer.

## Events

`App::emit` queues an event for the interface. The queue keeps a bounded number of events for when
the interface does not read them (in the background); with a full queue the oldest is dropped.
`next_event(timeout)` waits for the next event as JSON. A failed avatar fetch is logged, so the
reason is known when it is asked for again.

## Rooms

- `join` enters a room on another thread, which first closes the one before (both block); progress
  and the end arrive as events. A room left before it was entered is closed as soon as it opens
  (`tests/app.rs::leaving_while_a_room_is_joined_leaves_it`). While a room is open (also while
  joining) the new version is not downloaded. The room counter rises on join and leave, before the
  earlier room is closed, and events of a room that is no longer the current one are dropped: its
  `Ended` closes neither the new room for the updater nor its screen, which is what happens when the
  host hands the room over (`tests/app.rs::joining_another_room_is_not_the_end_of_the_first_one`).
  After `MoveToRoom` a room says nothing more. Only `Rumble` always passes, because a room stops the
  motors as it closes (`app::tests::more::an_earlier_room_only_stops_its_motors`). The updater's
  open-room flag changes under the same lock. The room is closed before the event is emitted, so
  whoever reads it already sees it closed.
- `leave` leaves the room (the new version may download again); closing only the session leaves
  the updater untouched.
- `join` carries whether the microphone starts muted (`muted`, required): the interface keeps that
  state from one room to the next, so whoever muted is not heard after a handover or a rejoin. The
  game volume is remembered here; it applies on join and live if already inside.
- Entering, even when it fails for lack of an account, opens and closes the room for the updater;
  the updater's own open/close does not count as a room.

## Waiting room and protocol versions

`lobby_start` opens the waiting room (closing it first if it was open, in case the server
changed); `lobby_stop` closes it and waits until it releases the network. When the server
rejects the waiting room because of the protocol version, the server is asked which protocol it
uses (on another thread) once per streak of rejections (the streak is forgotten when the waiting
room connects again), and the interface is told who is behind (`client_older`, `server_older`, or
`null` when they match). If it is the app, a check for the new version runs right away: at most
once an hour outside the interval, and never with checking turned off.

## Persistent devices

What lasts between sessions: gamepads, the surface, the decoders and touch settings. Gamepad
hot-plug events update them whether or not a room is open.

## Public items

| Item | What it does | Test |
|---|---|---|
| `App::new(store, device)` | The logic over a `SealedStore` and the device name: empty event queue (`EVENT_QUEUE` events), default `Devices`, unconfigured updater, game volume 100 % | `app::tests::calls_answer_ok_or_error_in_json` |
| `NOT_SIGNED_IN` | `"not signed in to any server yet"`: the error of `resume` without a saved session | `app::tests::calls_answer_ok_or_error_in_json` |
| `NOT_SIGNED_IN_CODE` | `"not_signed_in"`: the `code` that goes with `NOT_SIGNED_IN` | `app::tests::calls_answer_ok_or_error_in_json` |
| `NOT_IN_ROOM` | `"you are not in a room"`: the error of `set_mic_muted`, `set_video_paused`, `send_chat` and every image operation without a guest | `app::tests::more::room_settings_are_kept_and_room_calls_need_a_room`, `app::tests::more::images_need_a_room` |
| `App::devices()` | The persistent `Devices` (gamepads, surface, decoders, touch), for the JNI layer | `tests/app.rs::hot_plugged_gamepads_are_kept_in_the_devices_without_a_room` |
| `App::pad_added(device_id, key)` / `App::pad_removed(device_id)` | Gamepad hot-plug: replaces or removes the entry in `Devices` and forwards it to the guest if a room is open | `app::tests::more::pads_are_remembered_between_rooms`, `tests/app.rs::hot_plugged_gamepads_are_kept_in_the_devices_without_a_room` |
| `App::stop_lobby()` | Closes the waiting room and joins its thread; nothing when none is open | `app::tests::more::a_lobby_without_an_account_reports_offline_and_stops`, `tests/app.rs::stopping_a_waiting_room_that_is_not_open_does_nothing` |
| `App::updates()` | The shared `Updates`. No caller in the workspace: dead, untested | none |

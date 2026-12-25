# coroom-android: events

Part of [coroom-android](../android.md). What the interface receives from the logic: each
`UiEvent` travels as a JSON object with its `type` in `snake_case`, read by `Native.nextEvent`.
Texts inside events (errors, notices) come from the logic or the server; texts the interface adds
(titles, buttons) live in its resources.

| Event | Fields and meaning |
|---|---|
| `server_status` | Connection to the server (Home badge): whether signaling is open, RTT in ms when open |
| `invited` | A friend invites to their room: who, display name, room code |
| `presence` | A friend came online or went offline |
| `activity` | What a friend does: `idle`, `hosting` or `playing` |
| `own_rooms` | Rooms open with this account on other devices (Home offers them with one tap): code and device of each, oldest first; empty when none remain |
| `avatar` | Someone's avatar changed: who, version (`None`: removed) |
| `join_requested` | Someone asks to join this account's room open on another device |
| `join_declined` | The friend asked to join cannot now |
| `friend_requested` | A friend request arrived |
| `join_request_failed` | An entry request did not go out: the server's or the error's text, or `None` without a connection (the interface uses its own text) |
| `joined` | The host accepted: host name and safety number (groups of digits separated by spaces) |
| `connected` | Connected to the host by this path: `true` through the server relay |
| `quality` | Estimated link quality: RTT to the host in ms and `excellent`, `good`, `acceptable` or `poor` |
| `reconnecting` | The connection dropped and is retried: attempt, of how many, wait until the next in ms, why |
| `reconnected` | The connection is back (`true` through the relay) |
| `trouble` | A guest failure the room shows while `active` and removes when it comes again inactive: `connection_lost`, `reconnect_gave_up`, `no_video`, `controller_disconnected`, `audio_device_lost` (inactive once the system default took over: Android has no device list to choose from; host-side troubles stay out) |
| `video_codec` | The incoming video codec (`H.264`, `HEVC`, `AV1`) and detail (decoder, profile) |
| `members` | Who is in the room: id in the room (0 = host), account, display name, avatar version, whether it is this device |
| `chat` / `chat_history` / `chat_cleared` / `chat_rejected` | A chat message; the history on joining, oldest first; the host cleared the chat; the host rejected a message and why. A message carries the author's id in the room (0 = host), name, Unix time in ms, whether this device wrote it and its `image`, if any ([images.md](images.md)) |
| `chat_image` | An image moved on: its `id` and `progress` |
| `chat_outbox` | The images attached here that are no message yet, whole on every change: waiting in the tray, on their way or failed ([images.md](images.md)) |
| `move_to_room` | The host passes the room to another: new room code and who opens it |
| `warning` | A notice the interface shows without interrupting anything: a sentence ([sentence.md](sentence.md)) |
| `join_progress` | Progress of joining (the "Joining" list): `server`, `path`, `probe` or `keys`, and whether it finished |
| `pad_state` | The gamepad sent to the slot (only with a slot), sent on every change: slot, the gamepad (`None`: none), gamepads attached to the phone, whether the host has it pass-through (`None`: no answer yet), its state on the host (`ready`, `paused`, `failed`, or `None`), why it is converted (a sentence, `None` when unknown); why it failed on the host only goes to the log |
| `permissions` | What the host allows: keyboard and mouse (touch), gamepad slot if any |
| `rumble` | The motors of gamepad `device_id` (`InputDevice.getId()`) at these values until the next event; slot, large motor (low frequency) and small motor (high frequency), 0–65,535; `0` and `0` stop them |
| `ended` | The room session ended, with its error as a sentence if it ended because of one |
| `update` | The new version's state (Home and Settings), whole on every change ([update.md](update.md)) |
| `update_install` | Time to install: the verified APK's path, for the system installer |
| `protocol_mismatch` | The server rejected the connection because of the protocol version: server name, `client_older` (update the app) or `server_older`, both protocol numbers |

Mapping rules:
- Signaling messages show only what the interface cares about. The waiting room only sends entry
  requests, so an error there is its answer (the server's text). A protocol rejection is resolved
  by asking the server which protocol it uses and arrives as `protocol_mismatch`.
- Session events the interface does not need (host-side ones, diagnostics that only go to the log)
  are dropped. The gamepad state uses the field names `Events.kt` reads.

| Item | What it is | Test |
|---|---|---|
| `Member` | One `members` entry: `guest` (id in the room, 0 = host), `user`, `name`, `avatar` version, `you` | `events::tests::session_events_become_interface_events_and_host_ones_stay_out` |
| `Chat` | One chat message: `guest`, `name`, `text`, `at_unix_ms`, `own`, `image`; built from the session's `ChatLine` | `events::tests::session_events_become_interface_events_and_host_ones_stay_out` |
| `ChatImage` | An image as the interface draws it: `id`, `format` (`jpeg`, `png`, `gif`), `width`, `height`, `preview`, `progress` | `images::tests::view::the_interface_reads_these_fields` |
| `ImagePreview` | The blurred placeholder: `width`, `height` and its pixels as ARGB integers, what `Bitmap.createBitmap(int[], …)` takes | same test |
| `ImageProgress` | `state` (`tray`, `sending`, `waiting`, `fetching`, `ready`, `failed`, `gone`) and, while it travels, `done` of `total` bytes; `ImageProgress::at(state)` has no bytes to count | same test |
| `OutgoingImage` | One `chat_outbox` entry: `key` for the calls, `text` it goes with, `at_unix_ms`, `image`, and why it failed (`error`, a sentence) | same test |
| `from_lobby(event)` | Waiting-room event to `UiEvent`: online/offline become `server_status`, a failed send `join_request_failed`, signals per the rules above; `None` for a protocol rejection and for signals the interface does not use | `events::tests::lobby_signals_reach_the_interface_and_the_rest_stays_out` |
| `from_session(event)` | Room session event to `UiEvent`; the reconnection wait goes in ms (saturating), relay and audio problems become `warning`; `None` for host-side and diagnostic events | `events::tests::session_events_become_interface_events_and_host_ones_stay_out` |

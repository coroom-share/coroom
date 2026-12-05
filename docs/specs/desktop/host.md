# coroom desktop: host screen (`ui::screens::host`)

## overview

The "Share" screen of the host. Items carry no doc comments: documentation lives in this spec; state
queries, codec choices and hints are in [`host-items.md`](host-items.md).

Before the room opens, one top-to-bottom flow, each group with its title:

- **What to share**: Screen, Window or Voice only, with the monitor or window. Screen and Window
  send the audio of every application except the ones removed. Where the system picks the monitor
  or window with its own picker (the portal on Wayland), "Choose…" opens it at once and the choice
  is repeated with its restore token when the room opens; elsewhere the choice is made from the
  list here. The audio list holds the applications playing sound, refreshed every `REFRESH`.
- **Who to invite**, beside it: the live friends list; the marked friends are invited as soon as
  the server creates the room.
- **Quality**: three profiles (`QualityPreset`) with **Advanced** in its header, which unfolds
  resolution, fps, codec, encoder, the Auto bitrate cap, 4:4:4 and HDR. Each row says "Live" or
  "When the room opens" from `Video::when`. With Advanced folded everything fits without scrolling.
- **Audio and voice**: what is sent and who speaks.
- A fixed bottom bar with the summary of what will open and "Open the room", always visible: the
  page scrolls above it, never below it. There is no preview until the room opens (capture starts
  with it): a placeholder until then.

With the room open, on the same page:

- The header says which room it is and how it is doing, in a neutral badge ("Streaming",
  "Waiting for guests"; amber while a codec is being chosen): the live red of the stream already
  says that something is leaving, and green stays for links.
- The **seat row**: your seat first, each guest with the lamp of its link and the green ring while
  speaking, free seats numbered up to the minimum; the same in words ("2 guests · direct and
  relay"). Beside it the **ticket** with the room code in signage lettering (falling letter by
  letter when the room is created) and copy on the stub.
- The **tray** of friends asking to join (`JoinRequest`): each request a highlighted ticket with
  "Let in" on the stub (primary, or normal while the room shows "Share this" or "Share screen or
  window": `request_kind`); requests fall in when they arrive, show their remaining time and fold away
  after `JOIN_REQUEST_TTL`.
- **The stream**: what is shared in its frame, red while it leaves this computer, with the "Live"
  pilot and the time streaming since the room exists (they glow once when they start, then stay
  still), the codec line ("AV1 by NVENC" and nothing more, cut with "…" in one line if it does not
  fit; `apps/desktop/tests/codec_line.rs`), "Change source" (the same picker, opening at its height) and "Stop sharing", both
  disabled with "Choose a source below or cancel" beside them while the picker is open; or
  "You're not sharing anything" for a voice-only room.
- **People**: "Pause keyboard and controllers" says "Nobody to pause yet" beside it while it is
  disabled; one fixed-height row per person (seat with lamp and voice ring, name with "Watching"
  or "Voice only" and "Speaking", how the link arrives, what the person may do, latency always
  visible) with a drop-down (permissions, controller, volume, safety number, hand the room over,
  kick) that only opens or closes on a click.
- **Audio and voice** (what is sent, microphone and output), **quality**, who else to invite and,
  on the right, the room chat.
- **Room failures** (`alert.rs`, texts in `room-notices.ftl`): one inline notice at the top of
  the room page, the first of the notices. If the failure lasts over `NOTIFY_AFTER` (3 s) the same
  text goes once as a desktop notification (`Effect::RoomNotify`); a final state reached after
  that is told at once. The notice leaves by itself when the failure ends.
  - Driven by `SessionEvent::Trouble` (`on_trouble`): an active trouble raises its notice; its
    end clears it only if it is still the one shown.
  - `ServerLost`: "Server lost. Retrying…" (the room stays open); final `ServerUnreachable`:
    "Server unreachable." + "Close the room" (asks first, as the header button does). While
    either shows, the header's server pill and your own lamp read offline (`App::server_online`).
  - `EncoderStopped`: "Video encoder stopped. Restarting…"; while it or `EncoderFailed` lasts the
    live clock pauses (it resumes where it stopped) and the card border and "Streaming" badge go
    idle. Final `EncoderFailed`: "Video encoder failed." + "Choose automatic", which sets the
    encoder setting to Automatic and applies it.

## files

All under `apps/desktop/src/ui/screens/host/`. `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `choice.rs` | Pre-room choices: `REFRESH`, `SourceChoice`, `ShareMode`, `TargetOption`, `Pick`/`pick`, `ShareOptions`, `AudioRow`, `PadSlot`, `PadMode` |
| `room.rs` | Open-room data: `Room`, `GuestAction`, `JoinRequest`, `Person`, `Fold`, `LeavingGuest`, `LeavingRequest`, `RoomMotion`, `Takeover`, `Sharing` |
| `state.rs` | `State`, the screen state, and its accessors |
| `alert.rs` | Room failures: `HostAlert`, `Alerting`, `raise`, `clear`, `alert_tick`, live clock pause |
| `msg.rs` | `Msg`, every user action of the screen |
| `update.rs`, `update_room.rs` | `update`: messages before the room and inside it |
| `actions.rs` | Actions from other screens: `offer_handoff`, `accept_handoff`, `refresh`, `on_friends`, `on_join_requested` |
| `share.rs` | Share picker results: `live_label`, `on_share_options`, `on_share_picked`, `on_restore_token`, `pad_choices` |
| `events.rs`, `events_room.rs` | `on_event`; room events: guests changing, the room ending, the source switching |
| `session.rs`, `session_guests.rs` | `SessionEvent` handling, marked invitations, guest departures and hand-over replies |
| `video.rs` | Which video options changed, and applying them to the open room |
| `tick.rs` | Time: `tick`, `next_tick`, `animating`, `settle` (join request expiry, motion) |
| `labels.rs` | Text helpers: `resolution_label`, `preset_name`, `preset_short`, `preset_help` |
| `codecs.rs` | Codec and encoder choices and the 4:4:4 / HDR hints |
| `view.rs`, `view/*.rs` | `view`: one file per card (setup, source, invite, quality, advanced, audio, devices, header, ticket, requests, live, people, rows, pad, volume) |
| `shots.rs`, `shots/*.rs` | Screenshot scenes (`host_setup*`) and their sample data |
| `tests.rs`, `tests/*.rs` | Unit tests of private items |

## tests

- Unit (private items): `host/tests/` — picker, preview, refresh, requests, live, people, video, codecs, alert.
- Integration (public API, shared helpers in `apps/desktop/tests/common/host.rs`):
  `tests/host_room.rs`, `host_guests.rs`, `host_handoff.rs`, `host_share.rs`,
  `host_share_audio.rs`, `host_voices.rs`.
- `tests/l10n_loose.rs` skips `shots` and `tests` paths: they hold sample data, not UI text.

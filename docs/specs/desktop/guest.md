# coroom desktop: guest screen (`ui::screens::guest`)

## overview

The "Room" destination of the guest, the rail entry while inside someone else's room. Items carry
no doc comments: documentation lives in this spec; the public state queries, controller and text
helpers are in [`guest-items.md`](guest-items.md).

On entering, the **waiting room**: header with back (cancels the join) and the chat, the room code
in signage lettering, the seat row (who is known to be in the room, the host first; your own seat
is outlined, labelled "You", and fills when the connection completes) and the steps: signaling,
keys, connection (direct or by relay, with a ring that spins while paths are tried), quality and
video. Steps keep a fixed minimum height so nothing moves when a detail arrives. Before the video
comes the **quality estimate**: the RTT with the host, its level, and what the delay will be with
the pipeline added. It stays at least `ESTIMATE_DWELL`. The chat already works here, as soon as
the keys arrive. "See it already" skips the wait.

Then the **video** (it fades in over the last frame; with the rail to the left in a window):

- The **latency pill**, always visible at the top left ("14 ms · Direct", "61 ms · Relay ·
  provider network", "Reconnecting", "Offline"; no address, id or protocol name, which stay in
  Diagnostics): the RTT of the link with the scale used by the host screen and Diagnostics. Its
  lamp is the level's (green, amber, red), except that a relayed route is never green: it turns
  amber, as in Diagnostics. In full screen it shows with the bar, and for `PILL_FLASH` when the
  level changes.
  Its two segments keep the widest width they showed so the bar and the overlay copies match.
- The **top bar**, sliding down when the pointer moves and leaving after `motion::BAR_HIDE`: the
  room and what arrives ("AV1 · 1440p60 · 18.4 Mbit/s", or "Voice only"), three button groups
  (yours: microphone, game sound with its volume menu, video; control: immersive mode, kept as a
  placeholder when the host did not give keyboard and mouse, and drawn in the secondary overlay
  colour (3:1) with its reason on hover while the video is off; panel: Chat, People, Connection),
  full screen, and, apart and destructive, leave. It stays while the panel or sound menu is
  open, while reconnecting or with the video off, and never shows in immersive mode. The sound
  menu hangs from its button with the beak (`coroom_ui::beak::with_beak`), the tip at the bar's
  lower edge under the button's centre.
- **Who is talking**: one row per person with the green ring, entering from the left in the order
  they started.
- The **side panel** with the tabs Chat, People, Connection (the selected one with the soft accent
  fill and a 1 px accent rule, like a segmented selector), entering from the right (it does not
  hide by itself): beside the video, which fits the remaining width; over it only when the video
  would get narrower than 640 px (`beside.rs`). People opens with the seat row of the room and one
  row per person (volume, local mute remembered by name, safety number button for the host); your
  row says what the host lets you do and how your controller is doing.
- With no image (nobody shares, or the video is off), the **dimmed room**: the seat row with
  who is there and who talks instead of the picture, what happens in words and, if any, the
  action ("Turn video on"). Nothing shared is told by the host (`Sharing`); a host older than
  protocol 14 never says it and always shares.
- The **notice** at the bottom centre when taking keyboard and mouse or entering immersive mode
  (how to get out), gone after `NOTICE` without animation; the input hint beside it while the pill
  is visible; chat **bubbles** with the panel closed; the **controller picker**.

With keyboard and mouse taken or in immersive mode nothing animates (input is read on the thread
that draws). From the rail the guest can go to other pages without leaving the room
(`App::away_from_room`): voice and video go on, input is not sent and the controller rests in
its slot. Permission changes arrive as non-blocking toasts; the end of the session, as a dialog.

## behaviour notes

- **Panel**: opening enters from the right, closing leaves towards it, changing tab does not move
  it. A panel shortcut from another page returns to the room with the panel on that tab. People
  and Connection do nothing while connecting.
- **Voice volumes and mutes** are applied per MLS leaf, remembered by the member's name (volume
  once, on arrival; mute on every toggle), never for yourself. People who leave lose their mute
  and volume so a leaf reused by someone else starts clean. The game volume is applied when the
  session starts and remembered when the slider is released.
- **Video off** pauses input, leaves immersive mode and the bar stays; turning it on fades the
  picture in again over the last frame. The local probe (`coroom probe`) cannot turn it off.
- **Controller**: `pad_status` says which pad is sent and how it arrives, or why it does not
  reach the game (`PadProblem`): unreadable, none, chosen missing, not a pad, several to choose
  from, host does not answer within `PAD_ANSWER_WAIT`, host failed, host paused. Away from the
  room it rests. The picker shows with a slot and a controller list (the chosen controller as an
  exclusive option: soft fill and a 2 px accent border; only "Send" is filled) when opened by hand or when
  none is sent and some are connected (two or more, or only doubtful, or the chosen one is
  missing) and "Not now" was not pressed; a new slot reopens it. Pressing a button on a pad with
  the picker visible chooses it (the first list only marks how far it was seen). A pad that
  stops reaching the game is told in full with its reason; a given pad says why it does not
  reach the game instead of only the good news.
- **Hand-over**: the host offers its room to another host (`HandoffOffered`); accepting opens a
  voice room and answers with its code, after which this session ending is expected. A
  withdrawn offer closes the dialog and the new room, and the guest stays in the old one.
  `MoveToRoom` moves this guest to the new host's room without going through Home, keeping its
  mute.
- **Ending**: from the command line (`probe`, `join`) the session closes and prints its summary.
  Otherwise a clear dialog says why it ended (kicked, room closed) and immersive mode is
  released. A network ending in the video phase is not a dialog: it is the final room message
  (below). Leaving asks first, as `Esc` and the window close do.
- **Corrupt video**: decoder errors are counted in windows of `DECODE_WINDOW`; `DECODE_ERRORS_NOTICE`
  or more in a window raise one warning, at most once per `CORRUPT_NOTICE_PERIOD`.
- **Time**: `next_tick` is the next moment something changes without events (bar hides, pill
  stops showing, notice leaves, estimate dwell ends, a stall reaches `STALL_CUE`).
- **Pointer over UI** (`pointer_over_ui`): with the video in front, the interface only cares
  about the pointer over the rail, the top strip (pill, bar and its menu),
  the side panel, the bottom notice and bubbles, or with toasts on screen. Elsewhere it is video.

- **Room messages** (`alert.rs`, texts in `room-notices.ftl`): one centred pill over the video
  (`State::alert`, at most one; the first that applies wins). While one shows, the frame is
  dimmed (`VideoCover(DIMMED)`) and the bar's bitrate reads "—". Each leaves by itself when its
  failure ends; none makes a sound or toast.
  - `Unreachable`: the session ended by the network in the video phase. "Couldn't reconnect to
    the room." + "Join again" (`Msg::JoinAgain` starts a new join with the same code); the latency
    pill reads "Offline" in the error tone, and leaving closes the room at once.
  - `ConnectionLost`: while `SessionEvent::Reconnecting` lasts. "Connection lost.", no button;
    the latency pill reads "Reconnecting". In the waiting room the same text is a banner.
  - `NoVideo`: `SessionEvent::VideoStalled(true)` lasting `STALL_CUE` (0.5 s). "No video.
    Retrying…", no button. The latency pill keeps telling the truth about the connection.
  - `AudioLost`: `AudioIssue::SpeakerLost` or `MicLost` (the session already fell back to the
    system default). "Audio device lost." + "Choose", which opens the list of output (or input)
    devices under the pill ("Play sound on", `devices.rs`) and reloads it; picking one switches to
    it as Settings does and the message leaves. The frame is not dimmed. A device missing from the
    start (`…Unavailable`) is still a toast.
- **Release shortcut** (`Ctrl+Alt+R` by default): besides releasing the input, while a pill with
  a button shows it presses that button (`Msg::PressAlert`: "Join again", "Choose"). Host notices
  never answer a shortcut.
- **Session troubles** (`trouble.rs`, `on_trouble`): `SessionEvent::Trouble { trouble, active }`
  drives the messages: `ConnectionLost` sets or ends "Connection lost.", `ReconnectGaveUp` is the
  final `Unreachable` (and the ending that follows is no dialog), `NoVideo` is the stall (same
  0.5 s cue), `AudioDeviceLost` the audio pill (output or microphone), `ControllerDisconnected`
  the controller toast, at most one on screen.
- **Own controller lost** (B4): when the controller being sent disappears, a 4 s toast
  "Controller disconnected." (bottom right, no button) replaces the usual controller notices.

## files

All under `apps/desktop/src/ui/screens/guest/`. `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `consts.rs` | Durations and layout sizes of the screen |
| `types.rs` | `Stats`, `Phase`, `Tab`, `Notice`, `Estimate`, `Reconnecting`, `Pill`, `Msg`, `on` |
| `state.rs` | `State`, `State::new`, `State::volume` |
| `state_flags.rs` | `State` queries: `voice_only`, `input_taken`, `animating`, `next_tick`, `rtt_ms`, `level` |
| `state_bar.rs` | Bar, panel, cover and pill timing; `tick`, immersive and forwarding changes |
| `lifecycle.rs` | `start`, `leave`, `close`, `rail_shown`, `video_left`, `pointer_over_ui`, `pad_paused` |
| `update.rs` | `update` dispatch, panel messages, `place_panel` |
| `update_voice.rs`, `update_pads.rs`, `update_room.rs` | Voice and sound, controller, and room messages |
| `pad.rs`, `pad_status.rs` | Controller link types, picker choice, notices; `pad_status` |
| `events.rs`, `session.rs` | `on_event` (start, stats, end); `SessionEvent` handling |
| `pill.rs` | `pill`, `short_relay_reason` |
| `alert.rs`, `stalled.rs` | Room messages (`Alert`, `State::alert`, `alert_view`); stall timing |
| `trouble.rs` | `on_trouble`: session troubles to room messages; `controller_lost` |
| `devices.rs` | Audio device lost: `audio_issue`, the device list and its messages |
| `talking.rs` | Who is talking and in what order |
| `view_connecting.rs`, `view_steps.rs`, `view_waiting.rs` | Waiting room: page, steps and estimate card, header and seats |
| `view_video.rs`, `view_panel.rs` | `video` (stack of layers), `view`, `side_panel` |
| `view_bar.rs`, `view_bar_tail.rs`, `view_parts.rs` | Top bar, its buttons, sound menu, shared rows |
| `view_pill.rs`, `view_talking.rs`, `view_hints.rs` | Pill, talking rows, notice and input hint |
| `view_stage.rs`, `view_picker.rs`, `view_rail.rs` | Dimmed room, controller picker, rail footer |
| `view_people.rs`, `view_person.rs` | People tab and its rows |
| `view_connection.rs`, `view_connection_parts.rs` | Connection tab and its pieces |
| `shots.rs`, `shots/*.rs` | Screenshot scenes (`joined`, `guest_*`, `BUILDERS`, `sample_stats`) |
| `tests.rs`, `tests/*.rs` | Unit tests of private items |

## tests

- Unit (private items): `guest/tests/` — lifecycle, pill, connecting, pad, picker, offer,
  offer_room, panel, voices, voices_own, talking, input, notices, hints, stalled.
- `tests/l10n_loose.rs` skips `shots` and `tests` paths: they hold sample data, not UI text.
- `tests/shots.rs` renders every scene of `shots/builders.rs`.

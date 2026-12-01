# coroom-proto: input, input::event, input::pad, input::state, input::state::diff, input::error, input::packet, input::wire

## input

Guest input: events, packets and their wire format.

- Everything the guest presses or moves travels in **datagrams** of `Track::Input`, as `InputPacket`: the events (`InputEvent`) in order followed by the **full state** (`InputState`: pressed keys and buttons, accumulated motion and wheel, last absolute position, the slot's gamepad) as it stands after those events. With the state in every packet, losing a datagram never leaves a key stuck or a click unreleased: the host applies events when the sequence is contiguous and, if one is missing, reconciles its view with the incoming state (`InputState::diff`). The guest also repeats the state a few times after each change (`coroom_input::send`). Datagrams older than the last applied one are dropped. No key ever waits for a retransmission (unlike the former reliable stream).
- Only the declaration of a raw gamepad (`InputMessage` carrying `PadData::Device`) still uses the reliable **stream**: its HID descriptor does not fit in a datagram and is not urgent.
- Both are serialized with `postcard` and encrypted with the pairwise key (`coroom_crypto::input`). This crate only fixes the cleartext framing around them:

| Channel | Cleartext bytes | Rest |
|---|---|---|
| Datagram | `2` (media header version), `3` (`Track::Input`), `0`, `0`, `key_id` (u32 BE) | sealed by `coroom_crypto::input` |
| Stream | on open: `STREAM_VERSION` and `key_id` (u32 BE); then frames `length (u16 BE) ‖ sealed` | — |

- The first two datagram bytes match `ObjectHeader`, so a connection tells input datagrams from media ones by the track byte alone. `key_id` identifies the pairwise key (and thus the guest) when several guests arrive through the relay on one connection; it is not secret and needs no separate authentication: with another key the seal does not open.
- Each packet carries two timestamps for per-stage measurement: `sent_us`, time of its first event on the host clock (the host derives `received − captured`), and `queued_us`, how long that event waited on the guest before sending (capture → send).
- **Keys**: Linux **evdev** codes (`KEY_*`). **Mouse**: named buttons, relative motion in mouse units, absolute position in `0..=65535` of the host frame, wheel in 1/120 notch (positive = up and right, like `WHEEL_DELTA`). **Gamepads**: Xbox vocabulary; stick axes `i16` with positive = right and up, triggers `0..=i16::MAX`. Slots are numbered from 1.
- **Raw gamepads** (`PadData`): the guest declares its physical pad (`GamepadDevice`: name, VID/PID and, if HID, its descriptor and feature reports) over the stream, and sends each HID input report untouched (`PadData::Report`) by datagram in the packets' `pads` field, apart from events.

Constants:

| Name | Value | Meaning |
|---|---|---|
| `DATAGRAM_HEADER_LEN` | 8 | cleartext bytes before the sealed datagram body |
| `STREAM_PREAMBLE_LEN` | 5 | stream preamble (`STREAM_VERSION` + `key_id`) |
| `STREAM_VERSION` | 1 | stream format version |
| `MAX_STREAM_FRAME` | 16 KiB | max sealed stream frame (< `u16::MAX`, so the length prefix always fits) |
| `MAX_EVENTS` | 64 | events per packet/message (the sender groups or sums beyond) |
| `MAX_PRESSED_KEYS` | 32 | simultaneously pressed keys kept in a state |
| `DEFAULT_GAMEPAD_SLOTS` / `MAX_GAMEPAD_SLOTS` | 4 / 8 | default and max gamepad slots (`COROOM_MAX_GAMEPADS`) |
| `WHEEL_NOTCH` | 120 | one wheel notch in `InputEvent::Wheel` units |
| `MAX_PADS` | 16 | raw pad entries per packet/message |
| `MAX_PAD_NAME` | 128 | chars in a pad name |
| `MAX_FEATURES` | 32 | feature reports per pad |
| `MAX_FEATURE_BYTES` | 8 KiB | total bytes of a pad's feature reports |
| `KEEPALIVE_PRESSED` | 100 ms | guest repeats its state (no events) this often while something is pressed and nothing else is sent; a loss burst that eats a release and its short repeats cannot keep a key stuck longer than this. The host relies on these repeats (`STALE_AFTER`) |
| `KEEPALIVE_IDLE` | 500 ms | repeat period with nothing pressed (liveness signal) |
| `STALE_KEEPALIVES` | 10 | consecutive `KEEPALIVE_PRESSED` repeats the host treats as lost before releasing |
| `STALE_AFTER` | `KEEPALIVE_PRESSED × STALE_KEEPALIVES` | with no packet from a guest within this, the host releases what its view says the guest held, then reconciles with the next packet's state |
| `MAX_PACKET_BYTES` | 2048 | generous upper bound of a cleartext `InputPacket` within limits: `MAX_EVENTS` events of up to 11 bytes, a state with `MAX_PRESSED_KEYS` keys, `MAX_PADS` reports totalling `coroom_input::send::MAX_PAD_DATAGRAM_BYTES`, plus headers |

## input::event

- `MouseButton` {Left, Right, Middle, Back (rear side), Forward (front side)}; `ALL` in declaration order. Bit index in `InputState::buttons` = position in `ALL`.
- `GamepadKind` {Xbox}: pad type the host emulates (Xbox 360 compatible).
- `GamepadButton` (Xbox vocabulary; triggers are axes): A (bottom), B (right), X (left), Y (top), LeftBumper (LB), RightBumper (RB), Back/View, Start/Menu, Guide (center), LeftStick (LS click), RightStick (RS click), DPadUp/Down/Left/Right. `ALL` in declaration order; bit index in `GamepadState::buttons` = position in `ALL`.
- `GamepadAxis` {LeftX (+right), LeftY (+up), RightX, RightY, LeftTrigger (LT), RightTrigger (RT)}; triggers range `0..=i16::MAX`. `ALL` order = index into `GamepadState::axes`. `is_trigger()`.
- `InputEvent` (platform independent):
  - `Key { code, pressed }`: physical key by evdev code.
  - `MouseButton { button, pressed }`.
  - `MouseMove { dx, dy }`: relative (immersive mode), +x right, +y down.
  - `MouseMoveAbsolute { x, y }`: desktop mode, `0..=65535` of the host frame, 0 = left/top edge.
  - `Wheel { dx, dy }`: 1/120 notch units, positive = up/right.
  - `GamepadConnected { slot, kind }`, `GamepadDisconnected { slot }`, `GamepadButton { slot, button, pressed }`, `GamepadAxis { slot, axis, value }`.
  - `ReleaseAll`: release everything (focus loss, pause, kick).
  - `Text { ch }`: one Unicode char typed without a physical key (e.g. Android on-screen keyboard: accented letters, emoji); the host types it whole (press + release) without touching what is held. One per event. Not part of `InputState`: to survive datagram loss each text has a sequence number (`InputPacket::text_seq`) and the guest repeats it in following packets; the host types each number exactly once, in order.
- `EventClass` {KeyboardMouse, Gamepad(slot), Control}: the permission an event needs. `InputEvent::class()`: keys, text, mouse and wheel → KeyboardMouse; gamepad events → Gamepad(slot); ReleaseAll → Control (none).
- `InputEvent::is_continuous()`: continuous motion (mouse move, absolute move, gamepad axis).

## input::pad

- `GamepadTransport`: how a guest's physical pad arrives.
  - `Hid { descriptor, features }`: the host creates a device with this report descriptor (`crate::hid`) and forwards reports untouched (`PadData::Report`). `features` are the feature reports (id and bytes, id included if any) the guest read from the pad when connecting it, used to answer the host driver when it requests them.
  - `XInput`: a wired Xbox pad; regular Xbox-vocabulary events plus the pad's identity (name, VID/PID).
  - `Converted { reason }`: cannot be sent raw (e.g. guest cannot read it raw); goes converted. `reason` is the wire text of a `PadNote` (≤256 chars); older peers may send free text.
- `PadNote`: why a pad goes converted, shared by guest and host so each side shows its own sentence: `NoRawInterface`, `NoPermission`, `HeldElsewhere`, `NotThisSystem`, `RawBroke` (guest side); `NotAGamepad`, `NeedsKeyboardMouse`, `HostCouldNotCreate`, `PassthroughStopped` (host side); `Unknown`. `wire()`: the fixed English text sent in `Converted { reason }` and in `GamepadStatus.note`; `of(text)`: back from a wire text (trailing `.`/space ignored, a longer text that starts with one counts), anything else `Unknown`. `Display`: the wire text, for the log.
- `GamepadDevice { name, vendor (VID), product (PID), version, bus, transport }`; `bus` uses Linux values (`BUS_USB` = 3, `BUS_BLUETOOTH` = 5): some drivers expect different reports over USB and Bluetooth.
- `PadData`: `Device { slot, device }` (stream: the slot's physical pad, on connect or slot change) or `Report { slot, data }` (datagram: one raw HID input report, with its report id if the descriptor uses ids). `slot()`.
- `PadData::check()` → `InputWireError::Pad(reason)` when: report empty or > `hid::MAX_REPORT_BYTES`; name > `MAX_PAD_NAME` chars; HID descriptor empty or > `hid::MAX_DESCRIPTOR`; > `MAX_FEATURES` feature reports, total > `MAX_FEATURE_BYTES`, or any feature > `hid::MAX_REPORT_BYTES`; converted reason > 256 chars.
- More than `MAX_PADS` entries in a packet or message → `InputWireError::Pad`.

## input::state

- `GamepadState { slot, kind, buttons (bit per GamepadButton::ALL), axes ([i16; 6] in GamepadAxis::ALL order) }`. `neutral(slot, kind)`: freshly connected, nothing pressed, axes at rest. `pressed(button)`.
- `InputState { keys, buttons, motion, wheel, absolute, gamepad }`: everything the guest holds after a packet's events.
  - `keys`: pressed evdev codes, sorted, unique, at most `MAX_PRESSED_KEYS` (extra presses are not recorded).
  - `buttons`: mouse buttons, bit per `MouseButton::ALL`.
  - `motion`, `wheel`: running sums of all `MouseMove` / `Wheel`, wrapping in `i32`: only the difference between two states matters.
  - `absolute`: last absolute position sent. `gamepad`: the slot's pad if connected.
- `apply(event)`: advances the state. Button/axis events for a slot other than the current pad are ignored; `GamepadDisconnected` only clears a matching slot; `Text` changes nothing (typed whole on the host).
- `release_all()`: clears keys and buttons; the pad stays connected, at rest.
- `key_pressed`, `mouse_pressed`, `any_pressed()` (any key/button pressed or pad away from rest).
- `check()`: `TooManyKeys(n)` if > `MAX_PRESSED_KEYS`; `Postcard("the state keys are not sorted")` if not strictly ascending.

## input::state::diff

- `InputState::diff(target)`: events taking `self` to `target`, for reconciliation after loss. Order: releases first (keys, mouse buttons, pad buttons — or `GamepadDisconnected` if the pad's slot/kind changed or it vanished), then presses, missing motion and wheel (wrapping differences), absolute position, `GamepadConnected` (if new pad) plus pad presses and changed axes. May exceed `MAX_EVENTS`: it is applied on the host, never serialized.
- Invariant (tested): applying `diff` to `from` yields `to`, except that an absolute position is never "forgotten": if `to.absolute` is `None` the previous one stays. `diff` of a state with itself is empty.

## input::error

- `InputWireError`: `Truncated`, `NotInput` (other version/track), `UnsupportedVersion(u8)` (stream), `BadFrameLength(usize)` (stream frame empty or > `MAX_STREAM_FRAME`), `TooManyEvents(usize)`, `TooManyKeys(usize)`, `Pad(String)`, `Postcard(String)` (invalid body, including trailing bytes). English `Display`.

## input::packet

- `InputPacket { seq, sent_us, queued_us, events, edge_seq, state, pads }`:
  - `seq`: datagram channel sequence (same one the seal authenticates).
  - `sent_us`: first event time in µs on the host clock (estimated via `Ping`/`Pong`, truncated to 32 bits); `0` while the offset is unknown. Without events (a state repeat), the send time.
  - `queued_us`: µs the first event waited on the guest before sending, saturated.
  - `edge_seq`: sequence number of the first event of `events` that is not continuous (`is_continuous`: motion and axes); following ones are consecutive (wrapping `u16`). Those events are always the last ones the guest still repeats (oldest first) followed by new ones, so the host knows which it already applied. Without such events, any value.
  - `state`: full state after `events`. `pads`: raw reports (`PadData::Report`).
  - `to_bytes()` / `from_bytes()`: postcard; checks `MAX_EVENTS`, state limits and pads; `from_bytes` rejects trailing bytes.
- `InputMessage { seq, pads }`: reliable stream message with raw pad declarations; `to_bytes`/`from_bytes` check pads and reject trailing bytes.
- `InputPacketRef<'a>`: borrowed view of an `InputPacket` serializing without copying; produces exactly the same bytes as `InputPacket::to_bytes` (postcard does not distinguish `Vec` from slice), so the host opens it with `InputPacket::from_bytes`. `write_to(buf)` checks limits, writes into `buf` without allocating and returns the written slice; with a `MAX_PACKET_BYTES` buffer it always fits.

## input::wire

- `datagram_header(key_id)`: the 8 cleartext datagram bytes. `is_input_datagram(bytes)`: version and track match (rest unchecked). `parse_datagram(bytes)` → `(key_id, sealed)`; `Truncated` if < 2 bytes or header incomplete, `NotInput` otherwise.
- `stream_preamble(key_id)` / `parse_stream_preamble(bytes)` (`UnsupportedVersion`).
- `stream_frame(sealed)`: `length (u16 BE) ‖ sealed`; `BadFrameLength` if empty or > `MAX_STREAM_FRAME`.
- `StreamFrames`: reassembles stream frames from arbitrary chunks: `new`, `extend`, `pending`, `next_frame()` (`Ok(None)` until complete; `BadFrameLength` on a zero or oversized length prefix).
- `seq_after(a, b)`: `a` is later than `b` with 32-bit circular arithmetic.

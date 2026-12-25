# coroom-android: guest and mouse

Part of [coroom-android](../android.md).

## guest

Inside a room: the guest session with MediaCodec on the view's `Surface`, AAudio, and the phone's
input (touch as a mouse, an attached mouse or touchpad, keyboard, on-screen keyboard text and
gamepads) toward the host.

Threads: one forwards the session's events until it ends; the gamepad thread follows, every
`IDLE_POLL`, the slot the host gives, passes its rumble to the app and updates the host frame size
for touch. Everything else arrives over JNI on the interface thread and returns at once.

- `JoinRequest`: room code, server (`None`: the last), with microphone (the app already holds the
  permission), start muted, game volume in percent (100 = unchanged).
- Presentation releases each MediaCodec frame to the `Surface`; only MediaCodec decoders exist, so
  no other image can be shown. The decoder for a codec is the preferred MediaCodec component plus
  fallbacks; the session opens the first that accepts the format and starts. The log names the
  components per codec, preferred first (`AV1: c2.example.av1.decoder · H.264: …`).
- Session configuration uses the saved account. The phone only joins: when a host offers to hand
  the room over, it answers "no" instead of leaving the host waiting.
- Room audio: the game through AAudio and the microphone with the voice preset. In a room entered
  without the permission the microphone stays closed, silent for the session, and opens the first
  time it is unmuted: a permission given inside the room works at once.
- `Devices` lasts longer than a session: attached gamepads (`InputDevice` id and key), the gesture
  thresholds of `ViewConfiguration` (AOSP values until the app gives the device's), the touch mode,
  the video view size and surface, and the `MediaCodecList` decoders.
- The host cursor is kept with its change number for the app to draw over the video; recent cursor
  shapes are kept (the oldest forgotten). `cursor` returns view pixels, `cursor_shape` the shape
  scaled like the video in ARGB (what `Bitmap.createBitmap(int[], …)` takes).
- `set_video_paused(true)` turns the video off: the host stops sending it and does not apply this
  guest's input, which releases here what was pressed (the host already released it). Touch,
  keyboard and mouse do not leave; gamepads keep their count so the gamepad keeps its slot. It is
  not remembered: each room starts with video on. It only fails without a session; a notice that
  does not reach the host while reconnecting is repeated by the next connection. With video off, a
  key belongs to Android (back goes back, as outside a room).
- Touch: `touch` returns when to call `touch_tick` (clock of `getEventTime()`), which decides the
  gesture with a still finger; the touch mode and gesture thresholds can change live.
- Gamepad state toward the interface (`pad_state`) is sent on every change, so the phone says
  whether its gamepad reaches the game and why not.
- Link figures for the connection pill use the latest values (`*_recent`), as on the desktop: the
  long window of the latency book takes tens of seconds to reflect a change.
- Chat images: `send_chat` sends what waits in the tray, each image as its own message and the text
  with the first; with an empty tray it is a plain message, and nothing at all without text. A text
  the session would refuse is an error before anything is sent, so the images stay in the tray. The
  queue is announced while it is still locked, so its events arrive in order; each room starts by
  announcing an empty one, and a guest that left announces nothing and takes no more images (one
  can still be being prepared when the room changes). A line that arrives brings the state its
  image has in the session; the echo of an own image takes its place in the queue only after the
  message was announced, so the interface never misses it.
- `leave` leaves the room and waits until everything is released.

| Item | What it does | Test |
|---|---|---|
| `Emit` | `Arc<dyn Fn(UiEvent) + Send + Sync>`: where the session, the gamepad thread and the updater send events | `update::tests::checks_only_when_due_and_enabled` |
| `Guest` | One room session with its input, audio control, touch mapper, `Mouse`, gamepads and cursor; dropping it stops the gamepad thread | `tests/guest.rs::a_joined_guest_takes_mouse_gamepad_and_audio_settings_until_it_leaves` |
| `Guest::join(store, devices, request, emit)` | Starts the session (network in the background) with the saved account and `Devices`; errors: no account, no identity, no MediaCodec decoder, session start | same test; `app::tests::more::joining_without_an_account_ends_with_the_reason` |
| `Guest::video_paused()` | Whether video is off for this guest (`false` on joining) | same test |
| `Guest::audio()` | The session's `AudioControl` (microphone mute, game gain), already set from `JoinRequest` | same test |
| `Guest::set_mic_muted(muted)` | Mutes or unmutes; the first unmute in a room entered without the microphone opens it, with an error when it does not open | `guest::tests::a_closed_microphone_is_silent_and_leaves_the_device_alone` |
| `Guest::add_image(key, picture)` | Leaves a prepared picture in the tray; error when it is full or the guest left | `images::tests::outbox::the_tray_holds_four_and_each_goes_as_its_own_message_with_the_text_first` |
| `Guest::send_chat(text)` | The tray with the text, or a plain message; error for a text the chat does not take and, for a plain message, without a session | `tests/guest.rs::a_joined_guest_takes_mouse_gamepad_and_audio_settings_until_it_leaves` |
| `Guest::retry_image(key)` / `Guest::remove_image(key)` | Sends a failed image again, with its text; takes an image out of the queue, cancelling its upload | `tests/guest.rs::images_wait_in_the_tray_and_a_refused_one_keeps_its_text` |
| `Guest::fetch_image(id)` | Asks the host for an image that was not downloaded by itself | same test |
| `Guest::image_bytes(id)` | The encoded bytes of an image of the queue or of the session | same test |
| `Guest::set_view(width, height)` | The video view size in pixels, for touch and the cursor | same test |
| `Guest::mouse_move(dx, dy)` / `Guest::mouse_wheel(h, v)` | Captured-mouse motion and wheel through `Mouse`; dropped with video off | same test |
| `Guest::mouse_button(button, down)` | A `MotionEvent.BUTTON_*`; `false` for no mouse button or video off | same test |
| `Guest::mouse_release()` | Releases every pressed mouse button and forgets remainders | same test |
| `Guest::pad_key(device_id, keycode, down, at)` / `Guest::pad_motion(device_id, axes, at)` | Gamepad button or axes (`axes[i] = getAxisValue(i)`); `false` for a gamepad not attached | same test |
| `Guest::pad_added(device_id, key)` / `Guest::pad_removed(device_id)` | Gamepad hot-plug inside the room | same test |
| `pad_list(devices)` | Attached gamepads as JSON, one per `PadKey`: `device_id`, `name`, `vendor`, `product` | `guest::tests::pads_are_listed_once_per_key` |
| `CursorSlot` | The host cursor and its change number, plus the last `CURSOR_SHAPES` (16) shapes; filled by the frame sink | `guest::tests::the_cursor_slot_counts_changes_and_keeps_recent_shapes` |
| `CursorSlot::current()` | `(change number, cursor)`; the number rises only when the cursor changes | same test |

`Guest::join` is covered on the host with a saved account pointing to a closed local port: the
session starts and its network fails in the background, which is enough for the input calls.

## mouse

A mouse or touchpad attached to the phone, with the pointer captured over the video
(`View.requestPointerCapture`): relative motion, buttons and wheel, like the desktop's immersive
mode; and on-screen keyboard text (ñ, á, emoji) that is no key. Only the translation lives here,
without JNI.

- Android gives motion and wheel as `float` and the protocol uses integers: what does not reach one
  unit is kept for the next event, so no slow movement is lost.
- Buttons: `BUTTON_PRIMARY`, `SECONDARY`, `TERTIARY`, `BACK`, `FORWARD` map to protocol buttons;
  others (stylus buttons) are not mouse buttons. An event is emitted only when something changes
  (pressing twice is not a second click). Pressed buttons are remembered so `release` lets go of all
  of them and forgets the remainders.
- Wheel: Android detents, +1 = right and up per detent, with fractions from touchpads and
  high-resolution wheels.
- Text becomes one event per character; control characters (newlines, tabs, delete) are not text.

| Item | What it does | Test |
|---|---|---|
| `BUTTON_PRIMARY`, `BUTTON_SECONDARY`, `BUTTON_TERTIARY`, `BUTTON_BACK`, `BUTTON_FORWARD` | `MotionEvent.BUTTON_*` values 1, 2, 4, 8, 16 | `mouse::tests::android_buttons_map_to_mouse_buttons_once` |
| `button_from_android(button)` | Left, right, middle, back, forward; `None` for any other value | same test |
| `Mouse` | Remainders of motion and wheel and the pressed buttons | `mouse::tests::releasing_lets_go_of_every_pressed_button_and_forgets_the_rest` |
| `Mouse::motion(dx, dy)` | `MouseMove` with whole units, keeping the fraction; `None` below one unit or for non-finite values | `mouse::tests::slow_motion_adds_up_instead_of_being_lost` |
| `Mouse::button(button, down)` | `(is a mouse button, event only on change)` | `mouse::tests::android_buttons_map_to_mouse_buttons_once` |
| `Mouse::wheel(h, v)` | `Wheel` in `WHEEL_NOTCH` (120) units per detent, keeping the fraction | `mouse::tests::the_wheel_goes_in_120ths_of_a_notch_up_and_right_positive` |
| `Mouse::release()` | Button releases for everything pressed; forgets remainders | `mouse::tests::releasing_lets_go_of_every_pressed_button_and_forgets_the_rest` |
| `text_events(text)` | One `Text` event per non-control character | `mouse::tests::text_is_sent_one_character_at_a_time_without_control_characters` |

# coroom-input: capture

## capture

Guest capture: events of the `winit` window → `InputEvent`. `InputCapture` does not touch the window:
it returns `Action`s that the window applies (send an event, grab or release the cursor, show or
hide the overlay, quit), so it is tested without a display.

- **Desktop mode** (default): free cursor; its position inside the video (minus the black bars) goes
  as `InputEvent::MouseMoveAbsolute` in `0..=65535` of the host frame.
- **Immersive mode**: the window grabs the cursor (`CursorGrabMode::Locked`, or `Confined` and
  re-centred when the compositor lacks `Locked`) and hides it; motion goes as `InputEvent::MouseMove`
  with the raw deltas of `DeviceEvent::MouseMotion`. If the cursor is released (focus lost), a click
  in the window grabs it again (that click is not sent).
- **Click to capture** (as in QEMU): with keyboard and mouse just granted, nothing is forwarded until
  the guest clicks on the video; that click does not reach the host. `Ctrl+Alt+R` and losing focus
  release forwarding (the permission stays, see `InputCapture::forwarding`) and another click
  recovers it. Releasing sends `InputEvent::ReleaseAll`. Gamepads do not depend on this: they do not
  clash with the guest desktop and keep going while there is a slot.
- **Keyboard** by physical key (`keymap`); auto-repeats are not sent (the host system repeats).
- **Wheel** in 1/120 of a notch: `LineDelta` × 120 and `PixelDelta` at `WHEEL_PIXELS_PER_NOTCH`
  (40) pixels per notch, keeping the remainders.
- **Shortcuts** (never sent to the host), always with `Ctrl+Alt`: `G` toggles immersive and desktop
  (entering immersive captures forwarding), `R` releases forwarding, `S` shows or hides the overlay,
  `C` the chat, `Q` quits, `M` mutes or unmutes the microphone, `V` the game audio, `J` shows or hides
  the gamepad panel, `I` turns the guest video off or on. Without keyboard permission `Esc` also
  quits.
- **AltGr is not Alt**: the Alt of a shortcut is the left one or one the system reports as Alt
  (`InputCapture::set_modifiers`). With an AltGr layout (Latin American, Spanish, German…) the right
  Alt is AltGr: on Linux it arrives as `AltRight` without the Alt modifier (it is
  `ISO_Level3_Shift`), on Windows as `AltRight` with a synthetic `ControlLeft` that `winit` drops and
  without Ctrl or Alt in the modifiers. So `AltGr+Q` (`@`) reaches the game and does not leave the
  room; with a layout without AltGr, `Ctrl+right Alt` still works.
- **Push to talk** (`InputCapture::set_push_to_talk`): the chosen key (`--ptt KEY`) does not go to
  the host; pressing and releasing it give `Action::PushToTalk`.
- **Focus**: losing it sends `InputEvent::ReleaseAll` and releases the cursor.

Only what the host allows (`Allowed`) is sent; without keyboard and mouse, nothing. What depends on
`winit` (`InputCapture`, `ShortcutKeys`, `mouse_button`) is not built on Android; permissions, mode,
`Action` and the black-bar arithmetic (`VideoRect`) work on every platform (the phone touch,
`touch`, uses them).

### Items

- `WHEEL_PIXELS_PER_NOTCH = 40.0`: smooth-scroll pixels (touchpad) that count as one wheel notch.
- `Allowed { keyboard_mouse, gamepad_slot }`: what the host allows this guest. `label()` is the
  overlay text: `view only`, `keyboard and mouse`, `gamepad in slot {slot}` or both joined with `, `.
- `CaptureMode::{Desktop (default, absolute, free cursor), Immersive (relative, grabbed cursor)}`;
  `label()` gives `desktop` or `immersive`.
- `Action`: `Send(InputEvent)`, `Grab(bool)` (grab or release the cursor), `ToggleOverlay`,
  `ToggleChat` (`C`), `Quit`, `ToggleMicMute` (`M`), `ToggleGameMute` (`V`), `TogglePads` (`J`),
  `ToggleVideo` (`I`), `PushToTalk(bool)` (the push-to-talk key went down or up).
- `VideoRect { x, y, width, height }`: where the video falls inside the surface that shows it (the
  window, the phone view), in its pixels: the host frame scaled without distortion and centred, with
  black bars on the sides or above and below. `width` and `height` are greater than 0.
  - `fit(frame, view)`: scaled by the limiting side, with that side exact (no rounding error from
    multiplying by the scale). Zero sizes count as 1, so it never divides by zero.
  - `absolute(x, y)`: position of the surface as `MouseMoveAbsolute` in `0..=65535` of the frame;
    outside the video (in the bars), the nearest edge; NaN gives 0.
- `whole(rest, value)` (crate): integer part of `rest + value`, keeping the remainder in `rest`.

## capture::desktop

`InputCapture` over the events of the guest's `winit` window (Android has no `winit`; touch goes
through `touch`).

- `ShortcutKeys`: letters of the shortcuts (always with `Ctrl+Alt`), changeable in the UI. Fields
  and defaults: `immersive` (`G`), `overlay` (`S`, overlay or connection panel), `chat` (`C`), `quit`
  (`Q`), `mic` (`M`), `game` (`V`, game audio), `pads` (`J`), `release` (`R`: stop forwarding until the
  next click on the video), `video` (`I`).
- `mouse_button(button)`: the wire button of a `winit` button, if it has one.
- `InputCapture::new()`: desktop mode, no permissions, focused window.
- `mode()`, `grabbed()` (cursor grabbed), `allowed()`, `forwarding()`: keyboard and mouse are
  forwarded now (there is permission and the guest clicked on the video without releasing it since,
  by shortcut or focus loss).
- `status_label()`: overlay text, `{permissions} · {mode} mode`.
- `set_host_frame(width, height)` (`HostFrameSize`) and `set_window_size(width, height)` (physical
  pixels).
- `set_allowed(allowed)`: new permissions; losing keyboard and mouse releases what is held and the
  cursor. Just granted, nothing is forwarded until the first click on the video.
- `release_forwarding()` (`Ctrl+Alt+R`): stops forwarding without touching the permission; releases
  what is held on the host and the grabbed cursor. A click on the video captures again.
- `release_held()`: releases on the host what is held and the grabbed cursor but keeps forwarding
  (the keyboard goes to the UI for a moment, as when typing in the chat). If push to talk was held,
  it closes the microphone: its release would go to the UI and never arrive here.
- `set_in_front(in_front)`: whether the video is in front (nothing covers it: a dialog, another
  screen). When it stops being so, keyboard and mouse go to the UI and later releases never arrive
  here, so it calls `release_held`.
- `push_to_talk_key(physical, pressed, repeat)`: the push-to-talk key with the keyboard in the UI but
  the room open (the guest turned the video off). If `physical` is that key, it opens or closes the
  microphone as with the video in front (`Some`, with the actions: the key is not the UI's);
  otherwise `None`. No shortcuts and no forwarding. The state is shared with the video-in-front
  path, so a key pressed with the video off is released properly once it is on, and vice versa.
- `set_push_to_talk(key)` (`None`: voice activation) and `set_shortcuts(shortcuts)`.
- `set_modifiers(ctrl, alt)`: Ctrl and Alt as the system sees them (`WindowEvent::ModifiersChanged`).
  It re-adjusts what the capture deduces from the keys (which can lag if a press arrived with the
  window unfocused) without sending anything. The system Alt never includes AltGr (neither on Linux,
  where it is another modifier, nor on Windows, where `winit` filters it): with it the right Alt of
  a layout without AltGr is valid. A shortcut needs some Ctrl and the left Alt, or an Alt the system
  calls Alt; before the first `ModifiersChanged`, only the left one.
- `set_immersive(immersive)`: switch mode like `Ctrl+Alt+G` (from a UI button). Asking for immersive
  is asking for the mouse for the game: it captures forwarding.
- `grab_failed()`: the window could not grab the cursor; back to desktop mode.
- `on_window_event(event)`: translates a window event. The click that captures forwarding is not
  the game's (nor its release). In desktop mode the host cursor moves to the guest cursor; in
  immersive mode the cursor is grabbed.
- `on_mouse_motion(dx, dy)`: raw mouse deltas (`DeviceEvent::MouseMotion`), only in immersive mode
  with the cursor grabbed.

### Tests

Unit tests in `capture/desktop/tests*.rs` cover AltGr on Linux and Windows layouts, click to
capture, release and recapture, chat and dialogs taking the keyboard with keys held, push to talk
with the video off, custom shortcut letters, black bars (1920×1080 in 1000×1000 gives a 1000×562.5
video with 218.75 px bars), wheel remainders and permission revocation.

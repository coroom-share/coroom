# coroom-input: android

## android

Keys and gamepads of the Android guest, with the numbers the app gives through JNI. It does not depend
on Android (it is built and tested on every platform): the Kotlin app passes the fields of
`KeyEvent`, `MotionEvent` and `InputDevice` as numbers and the usual `InputEvent`s come out.

- **Keys** (`evdev_from_android`): a physical keyboard (USB or Bluetooth) gives in
  `KeyEvent.getScanCode()` the Linux **evdev** code of the physical key, which is the wire format, and
  it is used as is (a French layout's `Q` key arrives as `KEY_Q` even though Android calls it
  `KEYCODE_A`). Without one (the on-screen keyboard, an IME) the Android `KEYCODE_*` is turned into
  evdev with the `KEYCODES` table, the key of a PC keyboard (characters that need Shift on a PC, like
  `@`, have no key of their own and are absent). Which keys are not forwarded (the phone's own volume
  and back) is decided by the app.
- **Gamepads** (`AndroidPads`): Android does not let apps read Bluetooth gamepads raw (HID), so they
  go **converted**, with the Xbox vocabulary Android already uses (`KEYCODE_BUTTON_*`, `AXIS_*`), the
  same values as the desktop `gilrs` path (`stick_value`, `trigger_value`, `AxisFilter`) and the same
  choice of which gamepad goes to the slot (`PadChoice`); they are announced through `PadLink` with
  `GamepadConnected`/`Disconnected` and `PadData::Device` with `GamepadTransport::Converted`.
- **Rumble**: what the host asks for the slot (`PadLink::rumble`) reaches `AndroidMotors`, which the
  app implements with the gamepad's `VibratorManager` (`InputDevice.getVibratorManager()`), with the
  one-time warning of `PadRumble` if it does not vibrate.

### Keys

- `keycode`: the `android.view.KeyEvent` constants used outside `KEYCODES` (`pad_button` and
  `AndroidPads::on_key`; test `android::tests::keys::pad_buttons_use_the_xbox_vocabulary`):
  `KEYCODE_BACK` 4 (some gamepads give the Back / View button like that), `KEYCODE_DPAD_UP` 19,
  `KEYCODE_DPAD_DOWN` 20, `KEYCODE_DPAD_LEFT` 21, `KEYCODE_DPAD_RIGHT` 22, `KEYCODE_MENU` 82 (some
  gamepads give Start / Menu like that), `KEYCODE_BUTTON_A` 96, `KEYCODE_BUTTON_B` 97,
  `KEYCODE_BUTTON_X` 99, `KEYCODE_BUTTON_Y` 100, `KEYCODE_BUTTON_L1` 102, `KEYCODE_BUTTON_R1` 103,
  `KEYCODE_BUTTON_L2` 104, `KEYCODE_BUTTON_R2` 105, `KEYCODE_BUTTON_THUMBL` 106,
  `KEYCODE_BUTTON_THUMBR` 107, `KEYCODE_BUTTON_START` 108, `KEYCODE_BUTTON_SELECT` 109,
  `KEYCODE_BUTTON_MODE` 110.
- `KEYCODES`: Android `KEYCODE_*` → evdev code, for keys without a scancode (on-screen keyboard, IME).
  From the constants of `android.view.KeyEvent` and `linux/input-event-codes.h`, like Android's
  `Generic.kl` reversed. Digits (`KEYCODE_0..9`, 7..16, to `KEY_0` 11 and `KEY_1..9` 2..10); letters
  (`KEYCODE_A..Z`, 29..54, to their QWERTY row key); US PC punctuation (comma, period, grave, minus,
  equals, brackets, backslash, semicolon, apostrophe, slash); modifiers (Alt, Shift, Ctrl, Meta left
  and right, Caps Lock, Scroll Lock, Num Lock); editing and navigation (Tab, Space, Enter, `DEL` as
  Backspace, Escape, `FORWARD_DEL` as Delete, Insert, Home, End, Page Up/Down, the d-pad as arrows,
  `SYSRQ` as Print Screen, `BREAK` as Pause, `MENU` as Compose, the context menu key); F1 to F12
  (`KEYCODE_F1..F12`, 131..142); the keypad (`KEYCODE_NUMPAD_*`, 144..163: digits, operators, dot,
  comma, Enter, equals, parentheses); media and applications (volume, mute, play/pause, stop, next,
  previous, rewind, fast forward, play, pause, eject, record, browser, mail, search, forward,
  bookmarks, calculator, sleep, wake up, brightness, help, cut, copy, paste, refresh); Japanese
  keyboards (Zenkaku/Hankaku, Muhenkan, Henkan, Katakana/Hiragana, Yen, Ro).
- `evdev_from_android(keycode, scancode)`: evdev code of a keyboard `KeyEvent`: its scancode
  (`getScanCode()`) if it is a Linux keyboard key (a physical keyboard), otherwise its `getKeyCode()`
  through `KEYCODES`. `None` when it is not a key for the host (gamepad buttons such as `BTN_SOUTH` =
  `0x130` go to `AndroidPads`; what has no PC key, like `KEYCODE_AT` or `KEYCODE_POWER`, neither).
- `pad_button(keycode)`: gamepad button of a gamepad `KEYCODE_*` (digital triggers and the d-pad
  apart).

### Gamepad events

- `axis`: the `android.view.MotionEvent` axis constants of a gamepad: `AXIS_X` (left stick,
  horizontal, `-1` left), `AXIS_Y` (left stick, vertical, `-1` up), `AXIS_Z` (right stick,
  horizontal), `AXIS_RZ` (right stick, vertical, `-1` up), `AXIS_HAT_X`/`AXIS_HAT_Y` (d-pad as an axis,
  `-1` left or up), `AXIS_LTRIGGER`/`AXIS_RTRIGGER` (triggers `0..=1`), `AXIS_GAS` (right trigger on
  some gamepads, and together with `AXIS_RTRIGGER` on others), `AXIS_BRAKE` (left trigger likewise).
  `AXIS_RX` (12) is not used.
- `PadAxes { x, y, z, rz, ltrigger, rtrigger, brake, gas, hat_x, hat_y }`: the axes of a gamepad
  `MotionEvent`, `getAxisValue(AXIS_*)` of each (0 when the gamepad lacks it, as Android gives).
  `AXES`: the axes `AndroidPads::on_motion` reads, to ask `MotionEvent` one by one. `set(axis, value)`
  sets axis `axis` (an `AXIS_*`; others are ignored). `from_values(values)`: with the values of `AXES`
  in that order (missing ones, 0).
- `event_instant(event_time_ms, uptime_ms)`: the `Instant` of an Android event: `event_time_ms` is its
  `getEventTime()` and `uptime_ms` the current `SystemClock.uptimeMillis()` (same clock): now minus
  what passed since, so the capture → send stage is measured from when the system read the gamepad.
  An event from the future (different clocks) is not moved ahead.
- `CONVERTED_REASON`: why an Android gamepad goes converted (for the host, in `PadData::Device`):
  the wire text of `PadNote::NotThisSystem`. `CONVERTED_KIND`: that note, for the UI gamepad list.

### AndroidPads

- `AndroidMotors` (`Send`): the motors of the phone's gamepads, driven by the app
  (`InputDevice.getVibratorManager()` of the gamepad, one effect per motor); the JNI bridge implements
  it by calling Kotlin. `set(device_id, slot, rumble)`: sets the motors of gamepad `device_id`
  (`InputDevice.getId()`), the one in slot `slot`, to `rumble` (valid until the next; `Rumble::OFF`
  stops them). An error says why it does not vibrate (no vibrator, for example) and is reported once.
- `DeviceMotors`: an Android gamepad seen as `Motors` of `PadRumble`. `RUMBLE_HELP`: what to check when
  an Android gamepad does not vibrate.
- `Device`: what is known of a connected gamepad: its key; buttons held (without the d-pad), in the
  order of `GamepadButton::ALL`; the d-pad by keys and by `HAT` axes (pressed if either says so); the
  digital triggers (`KEYCODE_BUTTON_L2`/`R2`) and whether the gamepad also gives them as an axis (then
  the keys are ignored: the axis already says how much); the last value of each trigger by axis;
  `trigger(index)` (0 left, 1 right) from 0 to 1.
- `AndroidPads`: the phone's gamepads by `InputDevice.getId()`: which goes to the slot and what it
  sends. Like the desktop `gilrs` thread (`gamepad::GamepadCapture`), one gamepad goes to the slot the
  host assigns (`set_slot`): the one the guest chooses or, in automatic mode, the last connected; on
  connection, disconnection or a slot change it is announced with `GamepadConnected`/
  `GamepadDisconnected` and `PadData::Device` (converted). There is no thread: the app calls from its
  own (with a lock if several) when gamepads connect and disconnect
  (`InputManager.InputDeviceListener`), with every gamepad `KeyEvent` and `MotionEvent`, and `poll`
  every `gamepad::IDLE_POLL` for rumble. Axes leave with each `MotionEvent` (Android already groups
  them), only when they change (`AxisFilter`). It keeps the gamepads in connection order, what was
  announced (slot and gamepad), and the declaration of the slot gamepad with when it left, to repeat
  it while the host has not answered (`PadLink::answered`).
  - `new(link, choice, motors)`: no gamepads nor slot. `set_slot(slot)` (`None`: no gamepad),
    `set_choice(choice)`, `pads()` (connected now, for the UI), `active()` (the `InputDevice.getId()`
    of the slot gamepad, and the slot).
  - `device_added(device_id, key)`: a connected gamepad (`onInputDeviceAdded`, or those present at
    start) with its `getVendorId()`, `getProductId()` and `getName()`. If it was already there
    (`onInputDeviceChanged`) only what is known about it is updated (a new name may make it stop being,
    or become, the chosen one); the same again announces nothing.
  - `device_removed(device_id)` (`onInputDeviceRemoved`); the one in use also `PadLink::unplugged`.
  - `on_key(device_id, keycode, pressed, at)`: a gamepad `KeyEvent` (`ACTION_DOWN` is `pressed`) at
    `at` (`event_instant`). `true` when it is a button of a connected gamepad: the app must not pass it
    to Android (`KEYCODE_BACK` would leave the screen) nor to the keyboard, even if it is not the slot
    gamepad. Auto-repeat is not sent.
  - `on_motion(device_id, axes, at)`: a gamepad `MotionEvent` (`SOURCE_JOYSTICK`) with its axes at
    `at`; `true` when it is from a connected gamepad. The d-pad as an axis is pressed past half (Android
    gives -1, 0 or 1). Triggers: some gamepads give them in `LTRIGGER`/`RTRIGGER`, others in
    `BRAKE`/`GAS` and others in both at once; the largest wins (and one axis per trigger). Android's
    vertical is positive down, the wire's up.
  - `poll()`: the rumble the host asks for the slot, to the gamepad in it (if it changed), and the
    declaration again while the host has not answered it.
  - Internals: `slot_of(device_id)` (the slot of `device_id` if it is the one in it), `trigger_axes`
    (notes the triggers and sends the changed axes with the pending sticks), `reassign` (which gamepad
    goes to which slot now, announcing what changes; a gamepad leaving the slot stops its motors and,
    like other converted gamepads, the host does not use the raw path).
  - Dropping it stops the motors.
- `finite(value)`: a usable axis value (NaN and infinities are 0).

Tests (`android/tests*.rs`) cover the key table against the desktop `winit` table (every `KEYCODE_*`
goes to the key of its name; those the desktop table lacks have no PC scancode: the Linux host injects
them anyway, the Windows one does not), gamepad buttons and axes, event time, declaration repeats,
slot changes, thresholds and dead zone, trigger variants, digital triggers ignored with analog ones,
the d-pad by axis and by keys at once, automatic and explicit choice, reconnection, and rumble
(nothing asked touches nothing, leaving the slot or ending stops, a failure is reported once).

# coroom-input

## overview

Input of coroom: keyboard, mouse and gamepads of a guest, captured on the guest and injected on the
host.

- **Model**: the events and their wire format are those of `coroom_proto::input`, re-exported at the
  crate root (`EventClass`, `GamepadAxis`, `GamepadButton`, `GamepadKind`, `InputEvent`,
  `MouseButton`): keys by **evdev** code, relative and absolute mouse, wheel in 1/120 of a notch,
  gamepads with the Xbox vocabulary, per slot.
- **Guest**: `capture::InputCapture` turns the events of the `winit` window into input (immersive and
  desktop modes, shortcuts); `gamepad::GamepadCapture` reads the gamepads with `gilrs`;
  `send::InputSender` batches, encrypts with the pairwise key (`coroom_crypto::input`) and sends over
  both channels. `script` plays a JSON sequence without a window (end-to-end tests and the 1000 Hz
  gate).
- **Host**: the `InputSink` trait (`inject`) with one backend per platform behind its feature:
  **libei** through the `RemoteDesktop` portal and **uinput** for gamepads on Linux
  (`linux-portal`), `SendInput` on Windows (`windows-sendinput`) with gamepads through the own UMDF2
  driver (`windows-vhid`); `RecordingSink` for tests. The session applies permissions and pause
  **before** calling the sink.
- `keymap`: physical `winit` key → evdev → Windows set 1 scancode.
- **Android guest** (the Kotlin app passes events through JNI as numbers): `touch` turns touch into
  mouse (trackpad or direct) and `android` turns keys into evdev and the (converted) gamepads into
  their slots, with rumble back to the app. Both are platform independent and tested on the desktop.
  On Android whatever depends on `winit` and `gilrs` is not built (`capture::InputCapture`, the
  `keymap` table, `gamepad::GamepadCapture`); the rest the session uses (permissions,
  `gamepad::PadLink`, `send`, `inject`, which there is `NullSink`) works the same.

| Module | Contents | Spec |
|---|---|---|
| `capture` | guest window events → `InputEvent` and window `Action`s | [capture](input/capture.md) |
| `gamepad` | gamepad link, choice, axis filter, outputs and rumble | [gamepad](input/gamepad.md) |
| `gamepad::desktop` | the `gilrs` thread and raw gamepads of the desktop guest | [gamepad-desktop](input/gamepad-desktop.md) |
| `hidraw`, `hidwin`, `hidtrace` | raw gamepad on Linux and Windows, HID diagnostics | [hid](input/hid.md) |
| `inject` | `InputSink`, platform sink, shared host state | [inject](input/inject.md), [inject-2](input/inject-2.md) |
| `inject::linux` | libei keyboard and mouse | [linux](input/linux.md) |
| `inject::linux` | uinput gamepads, rumble and `LinuxSink` | [uinput](input/uinput.md) |
| `inject::xkb` | typing text with the EI keyboard keymap | [xkb](input/xkb.md) |
| `inject::uhid` | raw gamepads as UHID devices | [uhid](input/uhid.md) |
| `inject::usbip` | raw gamepads as virtual USB devices | [usbip](input/usbip.md) |
| `inject::windows` | `SendInput` sink | [windows](input/windows.md) |
| `inject::windows_vhid` | client of the `coroomvhid` driver | [windows-vhid](input/windows-vhid.md), [windows-vhid-2](input/windows-vhid-2.md) |
| `keymap` | key tables | [keymap](input/keymap.md) |
| `script` | JSON input scripts | [script](input/script.md) |
| `send` | batching, encryption and sending | [send](input/send.md) |
| `touch` | Android touch → mouse | [touch](input/touch.md) |
| `android` | Android keys and gamepads | [android](input/android.md) |

## Cargo.toml

- Description: input for coroom: capture on the guest and injection on the host.
- Default features: `linux-portal`, `windows-sendinput`, `windows-vhid`. Each backend is only built
  on its system, so enabling both by default is harmless on the other.
- `linux-portal`: keyboard and mouse through libei (`RemoteDesktop` portal, with the XKB keymap of
  the EI keyboard read with `xkbcommon` for text) and gamepads through uinput (`evdev`, which is
  always present on Linux: it also drives the motors of the guest's own gamepads). Enables `reis`,
  `ashpd`, `tokio`, `rustix`, `xkbcommon`.
- `windows-sendinput`: keyboard and mouse through `SendInput`.
- `windows-vhid` (implies `windows-sendinput`): virtual gamepads through the own `coroomvhid` driver
  (UMDF2, `drivers/windows-vhid`). The format of its reports is built and tested on every platform.
- `winit` and `gilrs` are not dependencies on Android: `winit` pulls `android-activity` (which
  requires choosing an activity) and `gilrs` has no backend there; the app passes touch, keys and
  gamepads through JNI (`touch`, `android`).
- Windows dev-dependency `windows` with `Win32_UI_Input_XboxController`: `tests/windows_driver.rs`
  checks the installed driver through XInput (driver test job of `driver.yml`).

## lib

- `GuestId(u32)`: identifier of a guest in the room (the signalling one).
- `Rumble { strong, weak }`: state of the two rumble motors of a gamepad (the one of Linux
  `FF_RUMBLE` and of `XINPUT_VIBRATION`), valid until the next one. `strong` is the big
  (low-frequency) motor and `weak` the small (high-frequency) one, both `0..=65535`.
  `Rumble::OFF` stops both, `Rumble::new(strong, weak)` builds one, `is_on()` says whether any motor
  turns.
- `max_gamepads()`: gamepad slots of the room, `COROOM_MAX_GAMEPADS` clamped to `1..=8`
  (`coroom_proto::input::MAX_GAMEPAD_SLOTS`), or `DEFAULT_GAMEPAD_SLOTS` (4) when unset or invalid.

### InputError

| Variant | Meaning | `Display` |
|---|---|---|
| `NotPermitted(GuestId)` | the guest lacks permission for that input | `guest {id} is not allowed that input` |
| `PermissionDenied` | the user did not grant the system permission (the `RemoteDesktop` portal) | `the system input permission was denied (RemoteDesktop portal)` |
| `NotReady(String)` | no device yet (for example, waiting for the user to accept the portal) | `input is not ready yet: {what}` |
| `GamepadUnavailable(String)` | no virtual gamepad (Windows without the `coroomvhid` driver) | `virtual gamepad unavailable: {what}` |
| `NoSuchSlot(u8)` | the gamepad slot does not exist or is not assigned | `gamepad slot {slot} is not assigned` |
| `Uinput(String)` | the `uinput` device cannot be created (permissions on `/dev/uinput`) | the text itself |
| `Unsupported(String)` | the backend is not built or does not exist on this platform | `input unavailable: {what}` |
| `Backend(String)` | internal backend error | `input backend error: {what}` |

It implements `std::error::Error` without a source. Messages are in English; the desktop app shows
them through its own catalogs.

## Unsafe code

The workspace denies `unsafe_code`; this crate allows it only in native backends (`hidraw`, `hidwin`,
`inject::windows`, `inject::windows_vhid::driver`, `inject::xkb`, `send::fine_timers` and the
Windows driver test). Each block is recorded in `docs/development/unsafe.md`.

# coroom-session: readiness checks (`readiness`)

What the apps show before a room (Settings → Help and diagnostics, and the advisory line on Home):
whether this computer can share and whether it can join. The checks run without opening a room and
are cheap enough for start-up and focus changes. Nothing blocks on them: a failed check is only a
warning, and Share and Join stay enabled.

## types (`readiness/check.rs`)

- `Side::{Host, Guest}`: the Share section and the Join section.
- `Check`: one row. Host, in page order (`Check::HOST`): `RemoteControl` (others may control this
  computer), `ScreenCapture`, `VideoEncoder`, `VirtualControllers`, `HostAudio`. Guest
  (`Check::GUEST`): `ControllerChosen`, `ControllersReadable`, `VideoDecoder`, `GuestAudio`.
  `side()`, `of(side)`.
- `CheckState::{Ready, Checking, Failed(Failure)}`; `is_failed()`.
- `Failure`: why a row failed, as data; the apps give the sentence. `RemoteControlNotAllowed`,
  `RemoteControlRefused` (after a refused system dialog: no action, no advice),
  `RemoteControlUnavailable` (the system has no way to allow it), `NoScreenCapture`,
  `NoVideoEncoder`, `NoVirtualControllers`, `AudioUnavailable` (devices cannot be listed),
  `AudioDeviceMissing { output, name }` (a chosen device is gone; the system default never fails),
  `NoController`, `ChosenControllerMissing { name }`, `ControllersUnreadable`, `NoVideoDecoder`.
- `Fix::{Allow, ChooseDevice, ChooseController}`: the Coroom action a failure offers
  (`Failure::fix()`); none for the rest.
- `Readiness { states }`: the rows' states. `checking(checks)` (all spinning), `state(check)`,
  `set(check, state)`, `first_failed(side)` (where "Open diagnostics" puts the focus),
  `all_ready(side)` (the advisory line goes away).

## running (`readiness/run.rs`)

- `ReadinessInput { microphone, output, controllers, chosen }`: what the app knows: the chosen
  devices (`None` = system default), the connected controllers and the chosen one.
- `run(checks, input)` → `Readiness`; `run_one(check, input)` → `CheckState`. Blocking; the app runs
  them off the UI thread.
- `RemoteControl`: `inject::remote_control_ready` (else `RemoteControlUnavailable`);
  `ScreenCapture`: `capture::probe_screen_capture` (else `NoScreenCapture`); `VideoEncoder` and
  `VideoDecoder`: the codec capabilities, probed once per process; `VirtualControllers`:
  `inject::virtual_pads_ready`; `HostAudio`, `GuestAudio`: the chosen devices exist;
  `ControllerChosen`: the chosen one is connected (with automatic choice, at least one is);
  `ControllersReadable`: `gamepad::controllers_readable`. A failed probe logs its reason.

## allowing remote control (`readiness/allow.rs`)

- `allow_remote_control()` → `Result<(), RemoteControlError>`: runs the system permission
  (blocking). `RemoteControlError::{Refused, Unavailable(detail)}`. For now it returns `Ok`.

## in-room trouble (`remote::Trouble`)

`SessionEvent::Trouble { trouble, active }`: a failure the room's screens show while `active`, and
remove when it arrives again with `active: false`. `Trouble`: `ConnectionLost`, `ReconnectGaveUp`,
`ServerLost`, `ServerUnreachable`, `NoVideo`, `EncoderStopped`, `EncoderFailed`,
`ControllerDisconnected`, `AudioDeviceLost { output, fell_back }`. `is_final()`: true for
`ReconnectGaveUp`, `ServerUnreachable` and `EncoderFailed` (they stay, with their action);
`replaces()`: the passing trouble a final one takes the place of. `Display` is English for the
log. `Core::trouble(trouble, active)` emits it.

Emitted now (guest): `ConnectionLost` on the first reconnect attempt and cleared on reconnecting;
`ReconnectGaveUp` when the attempts run out; `NoVideo` with `VideoStalled`. The rest come with the
host, encoder, controller and audio behaviour.

## tests

`readiness/tests.rs`: sides and page order; first failure and all-ready; which failures offer an
action; the chosen controller must be connected; a missing chosen audio device fails and the
default never does; every check runs without a room and none is left `Checking`.

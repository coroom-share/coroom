# coroom-capture

## overview

Screen capture for coroom. Defines the `Capturer` trait implemented by the platform backends, each
behind its own Cargo feature (`docs/development/architecture-stack.md`): **Windows.Graphics.Capture** on Windows
(with dirty regions on Windows 11 24H2+) and **PipeWire** through the `ScreenCast` portal on Linux,
with DMA-BUF and explicit modifiers. Capture is event driven: the backend delivers a frame when the
game presents. The cursor is never captured inside the image; it travels as metadata (`CursorState`
with the position, `CursorShape` with the image of each shape).

Three backends:

- `synthetic::SyntheticCapturer`, always compiled: moving pattern at a fixed cadence for CI and A/B
  tests (`FramePixels::Bgra`; with HDR, `FramePixels::Rgba16F` with the block at 1000 nits).
- `pipewire` (feature `pipewire`, default; only active on Linux): `ScreenCast` portal. With
  `GpuFrames::DmaBuf` it negotiates DMA-BUF with explicit modifiers and delivers
  `FramePixels::DmaBuf` without touching the image; if the compositor cannot, shared memory copied
  to `FramePixels::Bgra`.
- `wgc` (feature `wgc`, default; only active on Windows): Windows.Graphics.Capture. With
  `GpuFrames::D3D11` it delivers the frame texture (`FramePixels::D3D11`); otherwise it copies it to
  a staging texture and reads it on the CPU.

`CapturedFrame::cpu_copies` says how many times the image was copied in CPU memory to deliver it (0
on the zero-copy path). `screen_capturer` returns the platform screen backend so callers need not
distinguish operating systems.

Features: `pipewire` and `wgc`, both default; each backend only compiles on its own OS, so enabling
both is harmless on the other. The `windows` dependency is not optional on Windows because
`FramePixels::D3D11` exists even without `wgc`.

## (crate root) free functions

| Function | Behaviour |
|---|---|
| `pick_share(kind)` | Opens the system picker to choose what to share now (the `ScreenCast` portal on Linux). `Ok(None)` where the UI lists targets itself (`share_targets`). |
| `share_targets(kind)` | Targets the UI may offer for `kind`. Empty if the system picks at start (the Linux portal shows its own dialog). Windows: monitors for `Screen`, `wgc::list_windows` for `App`. |
| `share_capturer(choice, on_token)` | Capturer for what `choice` names, with the portal session shared with input where there is one (like `screen_capturer_sharing_input`). `on_token` receives restore-token changes; with the token in `choice` and that sink, the portal dialog appears once instead of every run. On Windows the chosen target is pinned (see `share`). |
| `compiled_backends()` | Backends compiled into this binary, starting with `Synthetic`. |
| `screen_capturer()` | Platform screen capturer (portal on Linux, WGC on Windows). Without one: `CaptureError::Unsupported("this binary includes no screen capture for this system")`. |
| `screen_capturer_restoring(token, on_token)` | Like `screen_capturer`; on Linux restores a monitor choice from `restore_token` and reports the new token through `on_token`; no input sharing. Both ignored on Windows. |
| `screen_capturer_sharing_input()` | Screen capturer that shares its portal session with host input (`RemoteDesktop` + `ScreenCast` on Linux); with no portal (Windows) returns `None` for the share. |
| `share_capturer_with_input(choice, input_token, on_token)` | `share_capturer` that also restores the remote control permission saved by `allow_remote_control` (Linux; elsewhere the same as `share_capturer`). |
| `allow_remote_control()` | Asks the system for remote control without sharing: Linux opens the RemoteDesktop portal dialog (keyboard and pointer, persistent) and returns its restore token; elsewhere `Ok(None)`. `RemoteControlDenied::{Refused, Failed(detail)}`. |
| `probe_screen_capture()` | Checks whether the platform capture service answers without asking the user: Linux asks the portal `ScreenCast` interface version; Windows checks `GraphicsCaptureSession` is supported. `Ok(None)` if no screen backend is compiled. |

## Cargo.toml

- Description: screen capture for coroom behind the `Capturer` trait (WGC and PipeWire).
- Features: `default = ["pipewire", "wgc"]`. Each backend only compiles on its own OS, so enabling both by
  default is harmless on the other one. `pipewire` enables `pipewire`, `ashpd`, `tokio`, `tracing`, `rustix`;
  `wgc` enables `tracing`.
- `windows` is not optional on Windows: `FramePixels::D3D11` exists even without the `wgc` feature.
- `coroom-proto`: provides `fit`, so the synthetic capture's maximum size follows the same rule as the encoder
  and the session.
- `rustix` (Linux): monotonic clock, to date a frame from the compositor's `pts` stamp (`CLOCK_MONOTONIC`).
- dev: `coroom-testkit` (`timing_assert!`).

## Modules

- [types](capture/types.md): `platform`, `share`, `cursor`, `frame`, `frame::gpu`, `error`, `portal`, `capturer`
- [cursor](capture/cursor.md): host cursor metadata on Linux (shapes, position-only updates)
- [wgc](capture/wgc.md): `wgc`, `wgc::monitors`, `wgc::area`, `wgc::window_list`, `wgc::sample`, `wgc::device`, `wgc::cursor`, `wgc::clock`, `wgc::copier`, `wgc::copier::cpu`, `wgc::capturer`
- [wgc-2](capture/wgc-2.md): `wgc::capturer::session`, `wgc::capturer::fullscreen`
- [pipewire](capture/pipewire.md): `pipewire`, `pipewire::portal`, `pipewire::restore`, `pipewire::screencast`, `pipewire::input`, `pipewire::session`, `pipewire::diag`, `pipewire::buffer`, `pipewire::cursor`, `pipewire::pixels`, `pipewire::format`, `pipewire::params`, `pipewire::negotiate`, `pipewire::state`, `pipewire::process`, `pipewire::stream`, `pipewire::running`, `pipewire::capturer`
- [pipewire-2](capture/pipewire-2.md): `pipewire::capturing`
- [helpers](capture/helpers.md): `Tests`, `counters`, `idle`, `pool`, `pacer`, `mailbox`, `synthetic`

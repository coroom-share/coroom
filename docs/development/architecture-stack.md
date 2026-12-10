# Stack decisions

Part of the [architecture](architecture.md) (§3). Principle: the newest option backed by a standard
or an active project, nothing deprecated, and a declared fallback whenever a capability depends on
drivers or on drafts.

## Transport
QUIC (`quinn`): datagrams (RFC 9221) for video, audio and input; streams for control and MLS;
ECN/L4S (RFC 9330); TLS 1.3 with raw public keys (RFC 7250) pinned to the identity and the hybrid
X25519MLKEM768 key exchange (`rustls` + `aws-lc-rs`). **Fallback**: plain X25519 when the hybrid is
not negotiated.

## Signaling and API
HTTP/3 (`h3`) and WebTransport on the same UDP port; no WebSocket. **Fallback**: HTTP/2 with TLS
over TCP with `Alt-Svc`; Coroom's own QUIC streams with the same messages when WebTransport does
not match.

## Media protocol
Coroom's own minimal protocol with the Media over QUIC model (tracks, groups, objects) and a fixed
binary header; control with `postcard`. It is itself the fallback: `moq-transport` will be adopted
once the IETF finalizes it.

## FEC, NACK and rate control
- Adaptive RaptorQ FEC (RFC 6330), NACK with a cache, 1200 B payloads.
- SCReAM-style control (RFC 8298) with Coroom's own congestion controller in `quinn`: a report
  every 50 ms; queue measured against the minimum one-way delay over 500 ms (fast path with one
  report for queues ≥ 50 ms); growth bounded to 1.25 × what the receiver gets; 1 s wait after each
  cut; GCC loss thresholds.
- **Burst ceiling** for links with a policer: loss that depends on the rate (at least 600 objects,
  above the link's own loss plus a binomial margin) lowers the ceiling to what got through; if the
  loss does not drop with it, it is taken as random and undone. Without loss the ceiling does not
  move: short **periodic probes** of 16 datagrams at 1.25 × the ceiling raise it when it limits,
  every 4 s and doubling up to 64 s when they fail, remembering the previous one in case the rise
  loses; it is removed when the link passes the natural pacing rate.
- No user bitrate cap (the link limits it; minimum 0.5 Mbit/s). Start at 70 % of what the **link
  probe** measures (four trains of 64 datagrams per guest on connect, stepping up to 100 Mbit/s to
  also measure the headroom; dispersion measured by the receiver; a train that loses sets the burst
  ceiling from the start; 8 Mbit/s if none arrives).
- **Pacing** of each frame at 70 % of the probed rate (or 1.25 × the target if higher), capped at
  100 Mbit/s, within at most 30 % of the interval (an intra frame: 1 interval with measured
  headroom, 2 without); with a burst ceiling, at that ceiling within up to 85 % of the interval (an
  intra frame: 8) with the target at 70 % of the ceiling. FEC is subtracted from the encoder
  bitrate; the one-frame VBV follows the bitrate.
- **Fallback**: without ECN the queue is estimated from one-way delay; a resolution/fps ladder below
  the mode's floor.

## NAT traversal and relay
Candidates (IPv6 first, reflexive, the router WAN opened by PCP/NAT-PMP/UPnP, carrier-grade NAT,
local) and simultaneous QUIC open from a single socket. **Fallback**: a forwarding relay in the
server (TURN-like, RFC 8656) that does not terminate QUIC; the peer connection stays end to end.

## Cryptography
MLS (RFC 9420, `openmls`) for the room, SFrame (RFC 9605, AES-256-GCM) per frame and audio frame,
HPKE (RFC 9180) with X-Wing (X25519 + ML-KEM-768) for input; Ed25519 identity; hybrid Ed25519 +
ML-DSA-65 signatures behind the `pq-sign` feature (off by default). **Fallback**: ChaCha20-Poly1305
when the CPU does not accelerate AES; X-Wing has **no** fallback to X25519 (a tampered offer is
rejected).

## Capture
- Linux: PipeWire through the `ScreenCast` portal (`ashpd`), DMA-BUF with explicit modifiers,
  restore token; no XShm. **Fallback**: a CPU copy when zero-copy import fails.
- Windows: Windows.Graphics.Capture with the Windows 11 24H2 improvements (dirty regions, no
  border); no DXGI Desktop Duplication. **Fallback**: basic WGC on earlier versions.

## Codecs and negotiation
Vulkan Video through FFmpeg 8 (`h264_vulkan`, `hevc_vulkan`, `av1_vulkan`); order **AV1 → HEVC →
H.264** by the real capabilities of both ends, probed at startup (`coroom doctor`); low latency
(IPPP, one reference, infinite GOP with intra only on request, 4 slices). Spending follows the
image under a ceiling in every encoder (the rate-control target is each frame's ceiling, one-frame
VBV): NVENC in VBR with a QP floor; SVT-AV1, Vulkan Video (AV1 and H.264), AMF and QSV in CBR with a
QP floor and no filler (QSV AV1 in VBR); VA-API in QVBR and Vulkan HEVC in VBR; when an encoder
overshoots the ceiling its target is lowered until its frames fit (in VA-API and Vulkan HEVC, within
the same frame). **Fallback**: NVENC/NVDEC, AMF, QSV, VA-API in the same FFmpeg; software SVT-AV1,
dav1d, OpenH264. FFmpeg is LGPL and dynamically linked, never GPL.

## Zero copy
DMA-BUF → `VkImage` on Linux; WGC's D3D11 texture into the encoder's D3D11 pool on Windows;
decoding on `wgpu`'s `VkDevice`. **Fallback**: a CPU path at each step, counted in the summary and
the overlay.

## Audio
Linux: native PipeWire. Windows: WASAPI with per-process loopback. Opus (libopus 1.6.1) at 48 kHz,
10 ms frames, DRED on Linux and in-band FEC; voice with `webrtc-audio-processing` (AEC3, AGC2 and, at Basic
quality, NS) on Linux and Windows, the FastEnhancer M or L model (int8 with `coroom-denoise`, fp32 with `tract` without AVX2) for noise suppression
(typing and nearby voices too) and Coroom's own VAD. **Fallback**: output loopback
(`--audio system`); in-band FEC and PLC without DRED; Basic quality (WebRTC NS) for the model.

## Input
- Protocol 11: all input travels in datagrams with the events in order and the guest's **full
  state** in every packet (`InputState`); every event that is not motion carries a sequence number
  (`edge_seq`) and is sent again in the following datagrams for the state-repeat window, so the host
  applies each one once and in order even when the datagrams between a press and its release were
  lost, and reconciles what is left with the state; the guest repeats the state 3, 8 and 20 ms after
  each change; capture → injection is measured per stage (guest queue, network, injection).
- Text without a physical key (protocol 20: `InputEvent::Text`, one character per event, from the
  Android on-screen keyboard) is not in the state: it is numbered and repeated like every other
  event that is not motion, and the host types each number once and in order. On Linux it is typed with the key and modifiers that produce it in
  the active layout of the XKB keymap announced by the EI keyboard (read with `xkbcommon`), computed
  against the keyboard state (Caps Lock and other locks, and keys the guests hold, which are not
  released), or with a dead key plus another one from the host locale's compose table; what cannot
  be produced is dropped. On Windows it uses `KEYEVENTF_UNICODE`.
- Linux: libei through the `RemoteDesktop` portal (`reis`); converted gamepads through uinput and
  **pass-through** gamepads through UHID (the guest's gamepad with its VID/PID and HID descriptor,
  read on the guest with `hidraw` on Linux or `hidapi` on Windows; protocol 8: `PadData`,
  `GamepadMode`, `GamepadOutput`). Rumble of converted and wired Xbox gamepads returns as the state
  of both motors (protocol 18: `GamepadRumble`, from uinput `FF_RUMBLE` or `XInputSetState` in the
  Windows driver), and the guest applies it with an `FF_RUMBLE` effect on the gamepad's own `evdev`
  node on Linux (with `gilrs` force feedback off: its 50 ms refresh would also send zeros to
  pass-through gamepads) or with `gilrs` on Windows.
- Windows: `SendInput` and Coroom's own user-mode **UMDF2** gamepad driver
  (`drivers/windows-vhid/`): pass-through gamepads as sources of the **Virtual HID Framework**
  (`vhf.sys`) and converted ones as four XInput **Xbox 360** gamepads (the XUSB interface of
  `xusb22`); no test signing, Secure Boot and HVCI untouched.
- **Fallback**: a warning when libei is missing (uinput does not depend on it); gamepad to keys
  (`--gamepad-to-keys`) without the driver.

## Render and UI
- Render: `wgpu` with the Vulkan backend to import decoded textures, `winit` with native Wayland;
  BT.709 and HDR10 (BT.2020 PQ) with an `Rgba16Float` surface; 4:4:4 and 120 fps when everyone
  supports them. **Fallback**: D3D12 on Windows when the import requires it; tone mapping to SDR
  without an HDR surface.
- UI: `iced` 0.14 at a low level (`iced_winit`, `iced_wgpu`) on the same `wgpu::Device` as the
  video; the interface is drawn into its own texture only when it changes, and the window
  compositor (`apps/desktop/src/ui/compose.rs`) delivers each video frame as soon as it arrives,
  from the `present` thread, with the interface on top (premultiplied alpha): presentation never
  waits for the interface to rebuild. Design system `coroom-ui`; texts in Fluent. **Fallback**: the
  embedded Inter font when the system one is missing.

## Server, packaging and observability
- `coroom-server`: `h3` and the relay on the same socket (the relay by the first byte of each
  datagram), `hyper` + `tokio-rustls` for TCP, SQLite (`sqlx`), the operator's PEM certificate (or
  self-signed), a distroless image; no certificate management and no internet dependency.
- Packaging: Flatpak (freedesktop 26.08 runtime, declared portals), signed MSIX and a portable
  `.zip`, Android APK, a multi-architecture image on GHCR; published by CI on pushes to `master`
  when the workspace version is new.
- Observability: `tracing` and a statistics overlay with stage timestamps; no external telemetry.

## Known limitations
- **`vendor/`**: `iced` 0.14 needs `wgpu` 27 and zero-copy video needs `wgpu` 30; `iced_wgpu` and
  `cryoglyph` are adapted in `vendor/` until an `iced` release is built on `wgpu` ≥ 30
  (`vendor/README.md`).
- **Windows gamepad driver**: UMDF2 (user mode), so it needs no Microsoft signature: CI signs each
  package with a one-time self-signed certificate whose key it deletes, and `install.ps1` trusts it
  on the machine (`drivers/windows-vhid/README.md`). CI installs it on Windows and tests it with the
  client. HID gamepads are created on the fly with the Virtual HID Framework from a control device;
  the four Xbox 360 devices exist from installation, but games only see them while Coroom uses
  them. The `xusb22` IOCTLs are undocumented; the values follow HIDMaestro.
- **Virtual gamepad ids**: the converted gamepad is an Xbox 360 (`045E:028E`) on Linux (uinput) and
  Windows (XUSB), so `xpad`, XInput, SDL and games recognize it without mapping; the pass-through
  gamepad (UHID on Linux, VHF on Windows) carries the physical one's VID/PID and descriptor. Only
  the generic Windows HID gamepad (when no Xbox 360 is free) uses VID/PID 0.
- **Device challenge**: it has no domain label of its own (separated by format and length, tested;
  security finding C-2).

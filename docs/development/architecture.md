# Architecture

## 1. Purpose and scope

Coroom is for playing remotely with friends: a host runs a game on their computer and the guests,
from theirs, see the game's video and hear its audio with the lowest possible latency, and drive
keyboard, mouse or virtual gamepads on the host; optionally they talk by voice inside the room.
There is one Rust desktop client (host and guest modes) for Linux, with native Wayland, and Windows
11 (Windows 10 22H2 at least); an Android guest; and a server the user hosts with Docker: accounts,
friends, rooms, signaling and relay in one binary that speaks HTTP/3 and WebTransport on a single
UDP port. Video, audio, voice and input are end-to-end encrypted (MLS, SFrame and HPKE): the server
never holds the keys, not even while relaying. Out of scope: macOS, a web client, recording,
remote clipboard, file transfer, general-purpose remote desktop and public rooms.

The rest of the architecture: [stack decisions and fallbacks](architecture-stack.md) (§3),
[how clients connect](architecture-network.md) (§4), and [security](security.md).

## 2. Latency budget

### 2.1 Theoretical maximum for a good experience

What counts is the latency streaming **adds** compared with playing in front of the host (playing
locally already costs 20–40 ms). The rule of thumb at 60 Hz is **overhead ≈ RTT + 7 ms** with a
tuned pipeline and **≈ RTT + 25 ms** in the typical case; at 120 Hz capture, game and presentation
halve and the pipeline itself drops from about 25 ms to about 13 ms.

| Level | Added overhead | Max RTT (typical pipeline, 25 ms) | Max RTT (tuned pipeline, 10 ms, 120 Hz) |
|---|---:|---:|---:|
| Excellent (shooters, fighting, rhythm) | ≤ 40 ms | ≤ 15 ms | ≤ 30 ms |
| **Good** (action, platformers, co-op) | **≤ 70 ms** | **≤ 45 ms** | **≤ 60 ms** |
| Acceptable (strategy, turn-based, casual) | ≤ 110 ms | ≤ 85 ms | ≤ 100 ms |
| Bad | > 110 ms | — | — |

**Maximum for a good experience**: RTT ≈ 50 ms between host and guest; 1080p60 in AV1 at
8–13 Mbit/s (HEVC 10–17, H.264 15–24; 1440p60 with ≥ 25 Mbit/s per guest); 4 players with gamepads
and 4 spectators per room (8 players with the relay and games that support it); voice for up to 16
participants; total overhead ≤ 70 ms. The app measures the RTT and shows the expected level before
entering the room. The host's useful upload must be ≥ 4× the bitrate of one stream, and an intra
frame is sent only at the start or when the guest asks, with a one-frame VBV (no intra-refresh: its
band, sweeping the screen frame by frame, flickers on a still image).

### 2.2 Budget per stage (glass-to-glass, 1080p60, in ms)

| Stage | Best case (LAN) | Typical (internet, RTT 30 ms) |
|---|---:|---:|
| Input sampling on the guest (1000 Hz mouse / 1000 Hz gamepad) | 0.5 | 2 |
| Encrypting and sending the input packet | 0.1 | 0.1 |
| Network guest → host | 0.5 | 15 |
| Injection (libei / uinput / `SendInput`) and read by the game | 0.5 | 1 |
| Game (simulation, render, present; also exists locally) | 16.7 | 25 |
| Capture (WGC / PipeWire) | 1 | 8 |
| Hardware encoding (no B-frames) | 2 | 4 |
| Packetizing, encryption and serialization on upload | 0.3 | 4 |
| Network host → guest | 0.5 | 15 |
| Jitter buffer | 0 | 3 |
| Hardware decoding | 1.5 | 3 |
| Presentation (0 with VRR or immediate mode) | 0 | 8 |
| Monitor response | 2 | 5 |
| **Total** | **≈ 26** | **≈ 93** |
| **Streaming overhead** | **≈ 6–7** | **≈ 53 (30 of them RTT)** |

Audio and voice: Opus in 10 ms frames, adaptive jitter buffer of 10–60 ms (one frame plus the p99
of the jitter measured over the last 2 s, in time rather than frames; it trims the leftover of a
stall at once and conceals the lost frame when the queue is empty), A/V sync with |A−V| < 40 ms and
mouth-to-ear voice on a LAN < 80 ms. Measured: isolated bench 30–31 ms from capture to speaker
(10 ms frame + jitter p99 + 0–10 ms phase + 10 ms device), voice 25 ms. Noise suppression with a
model adds its delay to the voice: 18 ms at Standard (FastEnhancer M), 20.5 ms at Advanced (L) and
none at Basic (WebRTC NS). Playback is **on demand**
in PipeWire: the device callback asks for each frame just when it needs it (exactly the samples the
graph requests, `requested`, with a quantum of 128/48000) and the jitter buffer stays at its target
without an extra frame. WASAPI uses `IAudioClient3` in low-latency shared mode with the device's
minimum period and falls back to classic mode without it.

Input: gamepads are read per event (`next_event_blocking`, axes at most at 1 kHz), with a keep-alive
repeat every 100 ms while something is pressed (500 ms at rest) and release on the host after 1 s
without packets; host statistics are published every 100 ms, outside the injection stage. Coroom's
own audio threads (receive and decrypt in `audio-net`, outside the network runtime; capture;
queued playback) ask for real-time priority: `SCHED_FIFO`, RealtimeKit or the Realtime portal on
Linux, MMCSS "Pro Audio" on Windows. Encryption is not a noticeable stage: with both layers (SFrame
and QUIC) the worst case stays under 0.2 ms per frame.

### 2.3 How it is measured

- **Stage timestamps**: each frame carries an id and eight timestamps (capture, encoded, encrypted,
  sent, received, decrypted, decoded, presented) in `crates/session` (`latency`). The host sends
  its own over the control stream (`FrameTiming`) and the guest places them on its clock with the
  clock offset estimated with `Ping`/`Pong`. The guest's "Connection" panel and Diagnostics show
  the breakdown.
- **`coroom probe`**: a local per-stage test without network or game
  (`cargo run --release -p coroom -- probe --headless --frames 600`, with `--codec`, `--encoder`,
  `--decoder` and `--json`); target p95 total < 25 ms at 1080p60. CI watches a regression bound of
  150 ms at 720p.
- **Timing thresholds that warn**: bounds that depend on machine speed use
  `coroom_testkit::timing_assert!`. Above them CI publishes "Timing warnings" without failing; what
  fails is the functional part (video, audio or input arrive and are whole).
  `COROOM_TIMING_STRICT=1` turns the warnings into failures on a quiet machine.
- **Benches with thresholds** in `crates/crypto` (they warn when exceeded): SFrame encrypt +
  decrypt of a 128 KB frame < 150 µs; HPKE seal + open < 1 ms; MLS `commit` with 8 members < 20 ms;
  input encryption < 5 µs.
- **In-process end-to-end tests**: direct remote session, through the relay and with simulated
  loss; A/B with SFrame on and off (p50 total difference < 0.5 ms; turning it off exists only in
  development builds); 1000 Hz mouse without loss; network matrix with `netem` profiles
  (`tools/netem.sh`) and a long-running `soak` test. Reference results: a synthetic 640×360 remote
  session at p50 total 8.8 ms direct and 9.9 ms through the relay on `127.0.0.1`; with 2 % loss and
  10 ± 5 ms simulated jitter, 300 of 300 frames presented and a 66 ms maximum gap; audio |A−V| p95
  21 ms and mouth-to-ear p95 57 ms.
- **Flash mode**: the host draws a marker and the time to presentation on the guest is measured
  (verifiable with a photodiode).

## 5. Crate layering

| Path | Contents |
|---|---|
| `crates/proto` | Media headers and control and signaling messages; no IO |
| `crates/crypto` | Identity, MLS, SFrame, HPKE/X-Wing, safety number, input encryption; benches |
| `crates/transport` | `quinn`, datagrams, RaptorQ, NACK, rate control, NAT, relay and API clients |
| `crates/capture` | `Capturer` trait; PipeWire, WGC and synthetic backends |
| `crates/codec` | `Encoder`/`Decoder` traits; FFmpeg with Vulkan Video and fallbacks, OpenH264, color |
| `crates/audio` | PipeWire, WASAPI, Opus, jitter, mixing, voice processing, A/V sync |
| `crates/input` | Capture on the guest; injection with libei, uinput, `SendInput` and virtual HID |
| `crates/render` | `wgpu` device shared with Vulkan Video, video layer, HDR, local cursor |
| `crates/session` | Host and guest state machines, permissions, clock, stage timestamps |
| `crates/ui` | `coroom-ui` design system for `iced`: tokens, theme, fonts, icons, components |
| `crates/testkit` | Test helpers (dev-dependencies only): `timing_assert!` |
| `apps/desktop` | `coroom` binary (app, `doctor`, `probe`, `host`, `join`, `login`…); `locales/` |
| `apps/android` | `libcoroom_android.so` for the Android guest (JNI bridge) |
| `apps/server` | `coroom-server` binary (HTTP/3, WebTransport, relay, SQLite, `/admin`) |
| `apps/vhci-attach` | `coroom-vhci-attach`: host helper that attaches virtual USB devices (vhci-hcd) |
| `drivers/windows-vhid` | UMDF2 user-mode virtual gamepad driver: VHF pass-through and Xbox 360 |
| `vendor/` | `iced_wgpu` and `cryoglyph` adapted to `wgpu` 30 |
| `deploy/`, `packaging/` | Docker Compose with a fictitious `.env.sample`; Flatpak, MSIX, Android |
| `fuzz/`, `tools/` | `cargo-fuzz` targets (separate workspace); `netem` profiles and FFmpeg |

Layer rules:
- `proto` and `crypto` depend on no workspace crate; neither does `ui`.
- `transport` depends only on `proto` and `crypto`; `capture` and `codec` only on `proto` (the
  shared `fit` rule for the maximum video size).
- `session` orchestrates `capture`, `codec`, `audio`, `input` and `transport` (plus `proto` and
  `crypto`).
- `apps/*` depend only on `session`, `render`, `transport` and `ui`.
- Each platform backend sits behind a trait and a Cargo `feature`; `cfg(target_os)` only inside the
  backend.

`apps/desktop/tests/layers/main.rs` reads every member's `Cargo.toml` and fails when a crate depends on
one its layer does not allow (normal and build dependencies count, including
`[target.'cfg(..)']`; dev-dependencies do not), and checks that it detects a violation.

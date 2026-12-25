# Dependencies

Why the workspace depends on what it does. Versions are pinned in `[workspace.dependencies]` of the
root `Cargo.toml`; the rules for adding one are in [`CONTRIBUTING.md`](../../CONTRIBUTING.md).

## Workspace
- `vendor/` (adapted third-party crates) and `fuzz/` (the fuzzing workspace, built with nightly)
  are excluded from the workspace.
- The crates are Apache-2.0; the server (`apps/server`) is AGPL-3.0-or-later.
- `coroom-codec` has no FFmpeg by default: `coroom-session` enables it outside Android, where
  MediaCodec decodes.

## Cryptography
- Identity signatures, and MLS, SFrame, HPKE and identity storage for end-to-end encryption.
- Fast AES-256-GCM for SFrame comes from the same provider, with the same features, as `rustls`.
- ML-DSA-65 (FIPS 204, RustCrypto) signs the hybrid identity behind the `pq-sign` feature of
  `coroom-crypto`, off by default.

## Server and network
- `quinn`'s `RttEstimator` is named only by Coroom's own congestion controller, at the same version
  as `quinn`.
- The system trust roots are used for the Coroom server in production (`ServerTrust::system_roots`).
- `std` of that dependency is enabled by `coroom-transport` except on 32-bit ARM.
- WebTransport (an IETF draft, [architecture-stack.md](architecture-stack.md)): the server uses the
  `h3` extension; the client uses the QPACK codec of `wtransport-proto` over the same
  `quinn::Endpoint` as the media.
- Server accounts in SQLite (runtime queries, no `DATABASE_URL` macros, Coroom's own embedded
  migrations), Argon2id, TLS over TCP, and console passwords without echo.

## Video, presentation and UI
- `wgpu` 30 and `winit` 0.30.
- FFmpeg 8 through `rsmpeg`, a maintained binding with FFmpeg 8 support (`ffmpeg-next` is in
  maintenance). FFmpeg is not a Cargo dependency: `crates/codec/build.rs` locates it
  (`tools/ffmpeg.lock`).
- Vulkan types and functions for the zero-copy path at the version `wgpu-hal` uses; no `loaded`
  feature: functions are loaded with the `vkGetInstanceProcAddr` of `wgpu` or FFmpeg.
- `iced` 0.14 at a low level, with `iced_winit` (`winit` 0.30 events) and `iced_wgpu` on the same
  `wgpu::Device` as the video presenter. `iced_wgpu` and its `cryoglyph` depend on `wgpu` 27 on
  crates.io; the copies in `vendor/` adapt them to `wgpu` 30 through `[patch.crates-io]`
  (`vendor/README.md`).
- `wayland-client`, at the version `winit` uses, for the clipboard, pasted images and dropped files
  on `winit`'s own connection: `winit` 0.30 receives no drops on Wayland, `iced`'s clipboard is text
  only and a program may have a single data device. So `iced_winit` goes without its `wayland`
  feature, and `winit` asks for `wayland-csd-adwaita` (the title in the window frame) itself.
  `wayland-server` only in the tests, for the compositor they talk to.
- System appearance: the `Settings` portal on Linux (with `ashpd`) and the registry on Windows.
- Pictures from the Windows clipboard: `clipboard-win`, which `iced_winit` already brings for text
  (through `window_clipboard`), at the same version.

## Platform capture, input and audio
- `ashpd` runs on `async-io`, not `tokio`: it shares one D-Bus connection per process, and with
  `tokio` its reader lived in the runtime that created it; when that runtime ended (portals are
  called from single-use runtimes) later calls waited forever. With `async-io`, zbus keeps it on
  its own thread.
- Real-time priority for audio threads: RealtimeKit (system bus) or the Realtime portal (in
  Flatpak), with the same zbus as ashpd and its blocking API; `libc` for `sched_setscheduler`,
  `gettid` and `RLIMIT_RTTIME`.
- Android guest (`apps/android`): safe bindings to the NDK (MediaCodec, AAudio, ANativeWindow) from
  rust-mobile and JNI for the bridge with the Kotlin interface; each crate enables only the NDK
  modules it uses.
- Windows guest: the raw HID gamepad (reports, features and the descriptor, which Windows does not
  provide and `hidapi` rebuilds from the preparsed data), a pure Rust backend without C.
- Input: `reis` (libei in Rust) speaks the EI protocol over the socket of the `RemoteDesktop`
  portal (`connect_to_eis`); `evdev` creates the virtual gamepads through uinput and drives the
  guest's gamepad motors on Linux; `gilrs` reads the guest's gamepads. `CLOCK_MONOTONIC` for EI
  timestamps, at the version `reis` uses. The XKB keymap announced by the EI keyboard decides which
  key and level produce each character of keyless text (`InputEvent::Text`); it links the system's
  libxkbcommon (and the Flatpak Platform's).
- Audio: `opusic-c` (libopus 1.6.1 bundled and built with CMake, no bindgen; DRED with its weights
  in the source, no downloads), `webrtc-audio-processing` (WebRTC 2.1 processing built with meson
  and ninja; on Windows with MSVC from the patched copy in `vendor/`), `coroom-denoise` (the
  FastEnhancer noise models and their int8 runtime, pure Rust, pinned by commit), `tract-onnx` and
  `realfft` (the same models in fp32 where the processor lacks AVX2; everything is embedded,
  nothing is downloaded) and
  `wasapi` (with per-process loopback).

## Texts, settings and images
- Fluent from Project Fluent: `fluent-bundle` formats, `fluent-syntax` reads the ids in tests and
  `unic-langid` names the language.
- Persistent app settings (`settings.toml`) and the layer tests read TOML.
- `winresource` (build dependency of the desktop app) embeds the icon and version resource in the
  Windows executable.
- The portable Windows zip of a new version is deflate, as made by `Compress-Archive`.
- PNG for the interface screenshots and for validating avatars on the server (decoded with limits
  and re-encoded). Avatars in the app: decode what the user picks (PNG, JPEG or WebP) with limits,
  crop, scale down and encode as PNG; no extra formats (`iced` uses it for its images).

## Profiles
- Tests in debug still optimize the crates that encode and convert video, RaptorQ FEC (unoptimized
  it takes milliseconds per frame and skews the media tests), Argon2id (seconds per password
  unoptimized), SFrame and aws-lc (twice the cost per packet; it added 1 ms per frame on the Linux
  runner to the test that measures it), PNG for the screenshots (42 of the 51 s of the `shots` test
  went to compression) and the avatar pipeline.
- Debug info is line tables only: readable backtraces at a fraction of the disk size (the full
  profile passes 20 GB with wgpu, openh264 and aws-lc).

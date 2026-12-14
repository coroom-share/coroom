# coroom-audio

## overview

Audio of coroom: the game audio and the room voice. The whole pipeline works at **48 kHz** with
frames of **10 ms** of interleaved `i16` PCM.

- **Capture** (`AudioSource`): on Linux, native **PipeWire** (`pipewire`: the node of each
  application, or the microphone); on Windows, **WASAPI** (`wasapi`: loopback of everything except
  coroom, per-process loopback and microphone). "Everything that plays" is, on both systems,
  everything except coroom, so the room voices never come back as game audio. On Android (the
  guest), **AAudio** (`aaudio`: the microphone with the system voice processing). For tests,
  `synthetic::ToneSource`, a sine with exact timestamps.
- **Playback** (`AudioSink`): PipeWire, WASAPI or AAudio, and `synthetic::CaptureSink`, which
  records what it plays. Every write returns when it will be heard (`Played`), for A/V sync.
- **Codec** (`codec`): Opus from libopus 1.6.1 (crate `opusic-c`) with the profiles
  `codec::Profile::Game` (stereo, restricted low delay) and `codec::Profile::Voice` (mono, VoIP,
  DTX, in-band FEC and, on Linux, DRED); PLC with `decode(None)`.
- Adaptive per-sender **jitter buffer** (`jitter::JitterBuffer`), **mixing** (`mix::Mixer`),
  **voice processing** (`processing::VoiceProcessor`: the WebRTC module on Linux and Windows and the FastEnhancer
  noise model) and **A/V
  sync** (`sync::AvSync`).

Platform backends sit behind the traits and a Cargo feature (`pipewire`, `wasapi`, `aaudio`,
`webrtc-apm`); `game_source`, `mic_source` and `playback_sink` pick the one of the platform.
Everything that depends on `target_os` lives in the private `platform` module and inside the
backend modules (`pipewire`, `wasapi`, `aaudio`, which carry their own `#![cfg(target_os)]`).

| Module | Contents |
|---|---|
| root | constants, `AudioFormat`, `AudioConfig`, `AudioError`, `Captured`, `Played`, `AudioSource`, `AudioSink`, `GameCapture`, devices, PCM helpers, platform selection |
| `apps` | per-application audio: `PlayingApp`, `AppFilter`, `AppMixSource` |
| `codec` | `OpusEncoder`, `OpusDecoder`, `Profile`, `Recovery` |
| `follow` | `Follower`: which device events move a stream on the default device |
| `jitter` | `JitterBuffer` and its results |
| `mix` | `Mixer` with per-sender gain and a peak limiter |
| `pacing` | `Pacing`: how much to write on each event of an event-driven playback device |
| `processing` | `VoiceProcessor`, `Vad`, `RenderFeed` |
| `realtime` | real-time priority for audio threads |
| `sync` | `AvSync`, the A/V offset estimator |
| `synthetic` | `ToneSource`, `CaptureSink`, `Recording` |
| `pipewire` | (Linux, feature `pipewire`) `MonitorSource`, `MicSource`, `PlaybackSink`, `list_devices` |
| `wasapi` | (Windows, feature `wasapi`) `LoopbackSource`, `ProcessLoopbackSource`, `MicSource`, `PlaybackSink`, `list_devices`, `process_loopback_status`, `app_key_for_pid` |
| `aaudio` | (Android, feature `aaudio`) `PlaybackSink`, `MicSource` |
| private `platform` | backend selection, the sample ring, format conversion, AAudio math, DRED, the WebRTC processor, real-time promotion |

## Cargo.toml

- Description: audio of coroom: capture, Opus, jitter, mixing and noise suppression.
- Default features: `pipewire`, `wasapi`, `bundled-opus`, `webrtc-apm`, `noise-model`. Each backend only
  compiles on its own system, so enabling all of them by default is harmless on the other one.
- `bundled-opus`: libopus bundled in the crate and built with CMake (without it, the system one).
- `webrtc-apm`: WebRTC voice processing (Linux and Windows: its build uses meson and ninja, plus
  `nm` and `objcopy` on Linux and Visual Studio on Windows).
- `noise-model`: the FastEnhancer noise suppression models (`coroom-denoise`, `tract-onnx` and
  `realfft`, about 7 MB of embedded models). On Android it only runs when the device has no noise suppression of
  its own (`ProcessingOptions::without_platform`).
- `aaudio`: AAudio on Android (the guest), not a default feature: the Android app builds with
  `--no-default-features --features bundled-opus,aaudio` (libopus with CMake and the NDK
  toolchain of `ANDROID_NDK_HOME`).
- Linux: `opusic-c`/`opusic-sys` with `dred` (deep redundancy of Opus 1.5+; Windows uses in-band
  FEC). `pipewire` with `v0_3_49`: `pw_buffer.requested`, what the graph asks for on each cycle
  (the backend writes exactly that; without the feature the crate does not even read it). The
  library has to be newer anyway: `pw_stream_get_nsec` is from PipeWire 1.1. Also `zbus` (the
  RealtimeKit and portal calls), `libc` and `webrtc-audio-processing` (`bundled`).
- Windows: `wasapi` and `windows` with the features for per-application audio sessions
  (`IsSystemSoundsSession`), the executable of each process and its parent (ToolHelp), COM and
  MMCSS.
- Android: `ndk` with `audio` and `api-level-28` (AAudio of API 28, Android 9: usage, content
  type and input preset of the stream); `rustix` with `process` and `thread` (`CLOCK_MONOTONIC`
  to compare with AAudio timestamps, and the nice value of the audio threads).
- Dev-dependency: `coroom-testkit` (`timing_assert!`).

## Modules

- [root](audio/root.md): constants, `format`, `error`, `device`, `pcm`
- [traits](audio/traits.md): `source` (`AudioSource`), `sink` (`AudioSink`), `GameCapture`
- [platform](audio/platform.md): `platform`, `platform::{linux, windows, android, other}`,
  `platform::group`, `platform::dred`, `platform::apm`, `realtime`, `platform::realtime`
- [ring](audio/ring.md): `platform::ring` (`Shared`, `Arrivals`, `Pull`)
- [device-math](audio/device-math.md): `platform::convert`, `platform::tuning`, `pacing`
- [codec](audio/codec.md): `codec`, `codec::encoder`, `codec::decoder`
- [follow](audio/follow.md): `follow` (`Follower`, `DeviceEvent`)
- [jitter](audio/jitter.md): `jitter` (algorithm and constants)
- [jitter-2](audio/jitter-2.md): `jitter` items, `jitter::push`, `jitter::pop`, `jitter::conceal`
- [mix](audio/mix.md): `mix`, `sync`
- [processing](audio/processing.md): `processing`, `processing::vad`, `processing::fallback`,
  `processing::voice`
- [apps](audio/apps.md): `apps`, `apps::filter`, `apps::source`, `apps::taps`
- [synthetic](audio/synthetic.md): `synthetic`, `synthetic::tone`, `synthetic::sink`,
  `synthetic::recording`
- [pipewire](audio/pipewire.md): `pipewire`, `pipewire::{stream, process, run, sources, sink, registry, apps}`
- [wasapi](audio/wasapi.md): `wasapi`, `wasapi::endpoint`, `wasapi::clock`, `wasapi::open`, `wasapi::shared`
- [wasapi-2](audio/wasapi-2.md): `wasapi::thread`, `wasapi::stream`, `wasapi::watch`, `wasapi::running`,
  `wasapi::sources`, `wasapi::sink`, `wasapi::devices`, `wasapi::sessions`
- [aaudio](audio/aaudio.md): `aaudio`, `aaudio::{stream, render, playing, open, sink, recording, mic}`
- [tests](audio/tests.md): unit and integration tests

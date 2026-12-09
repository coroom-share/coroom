# coroom-audio: processing

## processing

Processing of the captured voice: noise suppression, gain control, echo cancellation and voice
detection, on 10 ms mono frames.

- **Linux and Windows** (feature `webrtc-apm`): the WebRTC 2.1 processing module through the crate
  `webrtc-audio-processing` 2.1.0 (built with meson and ninja; on Windows with MSVC from the patched
  copy in `vendor/`): high-pass filter, high-level NS, adaptive digital AGC2 and **AEC3** with what
  is played as reference (`VoiceProcessor::feed_render` or, from the playback thread,
  `RenderFeed`). The crate takes a vector of one pointer per frame (8 bytes): the only allocation
  on the path. See `platform::apm`.
- **Noise model** (feature `noise-model`, every platform): with noise suppression on and quality
  Standard or Advanced, FastEnhancer (M or L, embedded in the binary, run with `tract`) replaces the
  WebRTC NS: it also removes typing and voices in the background. Chain: high-pass filter and AEC
  (one WebRTC module) → model → AGC2 (a second module, so the gain is measured on the clean voice)
  → VAD. See `processing::denoise`.
- **Without the feature** `webrtc-apm`: a simple fallback of our own: an RMS noise gate over the
  estimated noise floor and a slow gain control towards −20 dBFS, without AEC; with the model, the
  fallback only does the gain.
- **Android** (feature `aaudio`): the microphone opens with the `VOICE_COMMUNICATION` preset and
  the system cancels echo, suppresses noise and adjusts gain (`AudioSource::platform_processing`);
  the fallback only does what the system does not (`ProcessingOptions::without_platform`), so
  nothing is processed twice.
- **VAD**: WebRTC 2.x processing no longer has a voice detector (it was removed from the module),
  so `Vad` is ours on every platform: the level of the processed frame against the noise floor
  (the minimum of the last 1.5 s), with hysteresis: it enters with two frames above `floor + 10 dB`
  and leaves after 300 ms below `floor + 6 dB`.

DeepFilterNet is ruled out: its crate `deep_filter` has not published since July 2022 (0.2.5), and
the project does not depend on anything unmaintained. Its successor DPDFNet adds 50 ms; FastEnhancer
M adds 18 ms and keeps more of the voice.

| Item | Value / behaviour |
|---|---|
| `VAD_HANGOVER_FRAMES` | 30: frames below the threshold before speech is considered over (300 ms) |
| `VAD_ATTACK_FRAMES` | 2: frames above the threshold to start considering speech (20 ms) |
| `VAD_MIN_DBFS` | −45: level below which there is never speech (voice reaches the microphone between −40 and −10 dBFS and the AGC brings it towards −20) |
| `VAD_FLOOR_WINDOW` | 150: frames used to estimate the noise floor (minimum of the last 1.5 s) |
| `VAD_MAX_FLOOR_DBFS` | −40: highest noise floor: a tone or continuous voice longer than the window is not taken for noise |
| `DIGITAL_SILENCE_DBFS` | −100: level at which a frame is digital silence and does not count for the noise floor |

- `NoiseQuality::{Basic, Standard, Advanced}` (Standard by default; `ALL` in that order): Basic is
  the WebRTC NS (no added delay), Standard FastEnhancer M (18 ms) and Advanced FastEnhancer L
  (21 ms, about three times the processor of M).
- `ProcessingOptions { noise_suppression, noise_quality, gain_control, echo_cancellation }` (all
  `true` and Standard by default; echo cancellation only with the WebRTC module). `NONE`: no
  processing (only VAD), for synthetic test sources. `is_none()`: no noise suppression, gain or
  echo cancellation (the quality alone does nothing). `uses_model()`: noise suppression with a
  quality other than Basic in a binary with `noise-model`. `without_platform(platform)`: the same
  without what the system already
  applies to the capture; the `VoiceProcessor` is created with it so nothing is processed twice,
  and with system echo cancellation `VoiceProcessor::echo_cancellation` is `false` and playback
  gives it no reference.
- `backend_label()`: the processing implementation of this binary (`platform::apm::LABEL`).
- `VoiceFrame { speaking, level_dbfs }`: result of processing one frame: speech (VAD with
  hysteresis) and level of the processed frame in dBFS.

## processing::vad

`Vad`: voice detector with hysteresis over the level of each frame (`Default` = `new()`). The noise
floor is the minimum level of the last `VAD_FLOOR_WINDOW` frames (the pauses between syllables set
it), clamped to `[-90, VAD_MAX_FLOOR_DBFS]`; it starts at −90.

- `speaking()`, `floor_dbfs()`.
- `update(level_dbfs) -> bool`: processes the level of one frame (at least −120) and returns
  whether there is speech. Digital silence (a device not delivering yet, the processing delay) says
  nothing about the room noise and stays out of the floor. On threshold:
  `max(floor + 10, VAD_MIN_DBFS)`; off threshold: `max(floor + 6, VAD_MIN_DBFS − 5)`. Speech starts
  after `VAD_ATTACK_FRAMES` frames above on; while speaking, any frame above off refills the
  hangover, and it ends after `VAD_HANGOVER_FRAMES` frames at or below off.

## processing::fallback

- `Fallback`: our noise gate and slow gain. Target −20 dBFS, gain between −6 and +18 dB, changing
  at most 0.03 dB per frame (3 dB/s). The gate opens when the level exceeds the floor by 6 dB
  (gain 1, opening in about 10 ms) and otherwise closes towards 0.125 (about 50 ms). The AGC only
  moves while the VAD says speech; disabled, its gain is 0 dB. The total gain is applied through
  `soft_limit` when it differs from 1.
- `SOFT_KNEE` (0.7): knee of the soft limiter, as a fraction of full scale.
- `soft_limit(x)`: identity up to `SOFT_KNEE`, then `tanh` towards ±1 (never reaching it). Only the
  fallback voice uses it: the mix (`mix::Mixer`) is transparent and only limits what exceeds full
  scale.

## processing::voice

- `RenderFeed`: feeds the AEC with what is played, for the playback thread (`audio-play`). Clone of
  the processor's handle. `feed_render(frame, channels)`: passes one 10 ms frame of what is about
  to play (mono or interleaved stereo, mixed down to mono as `(l + r) / 65 536`); without AEC, or
  with a short frame, does nothing. An AEC failure on a reference frame does not stop the voice:
  it is ignored.
- `VoiceProcessor`: processing of the microphone voice (`Debug` shows options and backend).
  - `new(options)`: processor with `options`: the model when `uses_model()` (a load error is
    `Backend`), and the WebRTC module when available (two with the model, as in the chain above).
  - `set_noise(stage)`: changes the quality while running (from the voice thread, without
    stopping it): reconfigures the first WebRTC module in place (the `RenderFeed` stays valid),
    creates or drops the second and swaps the model. With noise suppression off (Android with
    the system's) it only records the quality. `noise_quality()`: the current one.
  - `backend()`: what really processes: `"model"`, `"webrtc"`, `"fallback"` or `"none"`.
  - `echo_cancellation()`: whether it cancels echo (only with the WebRTC module and the option).
  - `vad()`, `render_feed()`, `feed_render(frame, channels)`.
  - `process(frame) -> Result<VoiceFrame>`: processes in place one 10 ms mono frame of the
    microphone and says whether there is speech. `BufferTooSmall` below 480 samples. It runs the
    chain above (errors as `Backend`); without the WebRTC module the fallback runs unless the
    options are `NONE`. The VAD runs on the processed frame.

## processing::stage

- `NoiseStage`: the noise suppression of one quality, loaded ahead (`Send`), to hand to a running
  `VoiceProcessor`. `load(quality)`: loads the model of that quality (none for Basic or without
  `noise-model`; load errors as `Backend`), the slow part, off the voice thread. `quality()`.
- `split(options, model)`: the options of the two WebRTC modules: everything in the first without
  a model; with one, AEC in the first and AGC2 in the second.
- Tests: the quality changes on a running processor (Basic, Advanced, Standard) keeping the AEC,
  and without noise suppression no model is loaded.

## processing::denoise

FastEnhancer (48 kHz, MIT, `aask1357/fastenhancer`, release `onnx-48khz-v1`, the `_spec` models:
the spectrum goes in and out, the STFT is ours), run with `tract-onnx` in pure Rust: nothing is
downloaded and nothing leaves the computer. Without the feature `noise-model`, `Denoiser` is an
uninhabited type and `Denoiser::new` returns `Ok(None)`. `ENABLED`: whether the binary has it.

- `model`: `STANDARD` (`models/fastenhancer_m.onnx`, 2.1 MB) and `MAXIMUM`
  (`models/fastenhancer_l.onnx`, 4.6 MB) embedded with `include_bytes!`; a test checks their
  sha256 against the published files. `Model::load(bytes)` optimizes the graph and starts the
  recurrent caches at zero; `run(spectrum)` enhances one spectrum in place (513 bins as re, im) and
  keeps the caches for the next.
- `stft`: `FFT` 1024, `BINS` 513, periodic Hann window. `Stft::analyze` windows the last 1024
  samples (no centring); `synthesize` does the inverse FFT, windows again, adds the overlap and
  divides each output hop by the sum of the squared windows that cover it, so without a model the
  output is the input delayed by `FFT − hop`.
- `engine`: `STANDARD_HOP` 320 (M) and `MAXIMUM_HOP` 200 (L). `Frames` cuts the 480-sample frames
  into hops and joins the output again; it starts with `priming(hop)` samples of silence (the hop
  minus the greatest common divisor of 480 and the hop: 160) so that every 10 ms frame always has a
  whole output. Total delay: `FFT − hop + priming` = 864 samples (18 ms) with M and 984 (20.5 ms)
  with L. `Denoiser::new(quality)`: `None` for Basic; `process(frame)` in place.
- Tests (synthetic signals only, no recorded voices): the models are the published ones; the
  framing alone returns the input after the stated delay; both models lower hiss and typing by more
  than 20 dB and keep a synthetic voice within 3 dB; over a voice with typing the output is closer
  to the voice; silence stays silent; M processes faster than real time (`timing_assert!`).

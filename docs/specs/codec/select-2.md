# coroom-codec: select

## select

Choice of the concrete encoder and decoder of a codec. `EncoderSet` and `DecoderSet` hold which
codec/backend combinations may be used (what `Capabilities::probe` gave, maybe restricted by the
command line) and open the best one of a codec, moving to the next if one fails to configure.
`DecoderSet::with_output` says where decoders leave their images (`DecodeOutput`) and
`EncoderSet::gpu_input` which GPU images the preferred encoder accepts without copy (what the
session asks the capture for). On Android (feature `mediacodec`), `DecoderSet::android` starts
from what the app reads from `MediaCodecList` instead of the probe: it announces only what the
phone decodes in hardware and `DecoderSet::limits` says up to which size and rate.

Private submodules (types re-exported from `select`): `select::encoders` (`EncoderSet` basics and
`open`), `select::calibrated` (`Calibrated`, `open_calibrated`, `open_remembered`),
`select::decoders` (`StreamHint`, `DecodeLimits`, `DecoderSet` construction and filters),
`select::decoder_open` (format support and opening).

- `create_encoder(codec, backend)`: unconfigured encoder. H.264 software = OpenH264; everything
  else FFmpeg; without feature `ffmpeg` → `BackendUnavailable(backend)`.
- `create_decoder(codec, backend)`: decoder with CPU output. `create_decoder_with`(codec, backend,
  output): with the requested output (software decoders always leave the image on the CPU; test
  `api::select::software_h264_decodes_on_the_cpu_whatever_output_is_asked`).
  H.264 software = OpenH264; `MediaCodec` → `DecoderUnavailable(MediaCodec)` (it needs the
  component list and the surface: opened through `DecoderSet::android`); without `ffmpeg` →
  `DecoderUnavailable(backend)`.
- `gpu_input_for(backend)`: GPU images the encoder `backend` would accept without copy, without
  opening it (with Vulkan the device's DRM modifiers are queried). `None` for software and when
  `COROOM_ZERO_COPY=0`.

### EncoderSet

Usable encoders in preference order, plus an optional calibration cache file (JSON of the measured
calibration, `crate::calibrate`; without it, in memory only).

- `probe()` (from the probe), `new(list)` (sorted by preference), `openh264()` (always available).
- `with_calibration_cache(path)`: where to store the measured calibration of automatic mode (the
  app data directory); `None` = memory only for the process. `calibration_cache()`.
- `only_codec(Option)`, `only_backend(Option)`: filters (no-op on `None`). `available()`,
  `is_empty()`, `codecs()` (distinct codecs, preferred first).
- `gpu_input()`: GPU images accepted without copy by the preferred encoder (the first hardware one,
  which is what will be opened if it works); the session asks the capture before knowing which
  codec is negotiated.
- `supports(codec, format)`: any backend of `codec` supports `format` (`encoder_supports`).
- `open(config)`: open and configure the best encoder of `config.codec` that supports
  `config.format`; if one fails, try the next. A hardware one that the probe accepted but does not
  open triggers `Capabilities::forget_cache` (next start re-probes instead of trusting the cache).
  No candidate → `Unsupported("no {codec} encoder in {format} available")`, else the last error.
- `open_calibrated(config) -> (encoder, Option<Calibrated>)`: like `open`, but with **several**
  backends for the codec picks the one with lowest measured latency (`crate::calibrate`) instead
  of the first in the list. On a cache hit (same GPU and driver, codec, resolution class and
  format; in-process memory first, then the file) opens the stored one; if none, or the stored one
  no longer opens (another driver, busy GPU…; it is then forgotten from memory and file), measures
  all (a few tenths of a second; off the UI thread) and stores the winner. Ranking puts first those
  respecting the per-frame cap, then latency (`calibrate::rank`). If nothing measured, the reasons
  are logged through the FFmpeg log (`COROOM_FFMPEG_LOG=warning`): `calibration of {codec} in
  {format}: no candidate measured (…)`. If the cache cannot be written it carries on (only the
  saving is lost). If none measured or the measured ones no longer open, falls back to the
  preference list (`open`), whose error explains why if it fails too. With a single backend
  (explicit setting) nothing is calibrated and the second value is `None`.
- `open_remembered(config)`: like `open_calibrated` but **never measures** (with the screen already
  on air, opening and measuring several GPU encoders would make it stutter): opens what was
  calibrated for this key; if this codec was not calibrated, the backend that won for another codec
  on the same GPU and format (latency depends mainly on the engine: if NVENC won in AV1 it wins in
  H.264); with nothing stored, the preference list like `open`. Candidates must share adapter and
  pixel format; rank 0 = same key, 1 = other codec same resolution class, 2 = other class; within a
  group, those measured within the per-frame cap (`peak_ratio_milli / 1000 ≤
  calibrate::PEAK_TOLERANCE`) first, then p95. `Calibrated` is returned only for rank 0. Previously,
  renegotiating to another codec with the room open always opened the first of the list (Vulkan
  Video on Linux) even if calibration had chosen another.

### Calibrated

How the backend was chosen in `open_calibrated`: `backend`, `p95` and `p50` of the measured (or
stored) submit → packet latency, `kbit_s` (measured real bitrate), `from_cache` (from the cache —
same GPU, driver, codec, resolution and format — or measured now), `results` (all measurements of
this time, empty on a cache hit, for the log). `Display`: `{backend} chosen by calibration[ (stored)]:
p95 X.X ms, p50 X.X ms`.

### StreamHint, DecodeLimits

- `StreamHint { width, height, fps }`: what is known of the stream before opening the decoder (from
  `CodecSelected`): MediaCodec is configured to the real size and with `operating-rate`, and the
  output wait starts from the stream interval. Other backends do not need it.
- `DecodeLimits { max_width, max_height, max_fps }`: up to which size and rate a set decodes (what
  the guest announces in `Capabilities`).

### DecoderSet

Usable decoders in preference order and where they leave images; with feature `mediacodec`, also
the MediaCodec components and surface (`DecoderSet::android`). Equality: same combinations and same
CPU/GPU output (the concrete device is not compared).

- `probe()`, `new(list)` (sorted), `openh264()`.
- `android(decoders, surface)` (feature `mediacodec`): the phone's MediaCodec decoders — what the
  app read from `MediaCodecList`, chosen with `mediacodec::info::choose` (hardware only; per codec,
  `FEATURE_LowLatency` ones first) — with output on the surface of `surface`. The image stays on
  the GPU (in the view surface), no CPU copy (`DecodeOutput::Gpu { vulkan: None }`). What is
  announced to the host is `available()` and `limits()`, as with any other set; the session opens
  them with `open_format` or `open_stream`. `android_setup()`: the MediaCodec components if the set
  comes from `android`.
- `limits_for(codec)`: up to which size and rate `codec` decodes with what remains in the set, if
  known (Android: what `MediaCodecList` says of the preferred component; desktop: unknown, the
  session announces its usual limits).
- `limits()`: what can be announced whatever codec the host picks among those remaining: the
  minimum of each limit of `limits_for` (the `Capabilities` message carries a single size and
  rate). `None` if unknown.
- `with_output(output)`: where decoders leave images (default CPU). `COROOM_ZERO_COPY=0` forces
  CPU. `output()`.
- `only_codec`, `only_backend`, `without(excluded)` (the same set without the combinations that
  failed in the session: the next opened is the next in order), `available()` (what is announced
  to the host), `is_empty()`.
- `supports(codec, format)`: any backend of `codec` supports `format`: the `decoder_supports`
  table and, with MediaCodec, the profiles the component announces.
- `preferred_supports(codec, format)`: whether the decoder that would be used for `codec` (the
  first remaining) supports `format`: what the guest can accept without switching decoders. An
  NVDEC HEVC that does not do 4:4:4 is not swapped for FFmpeg `hevc` on the CPU just because 4:4:4
  was asked.
- `open(codec)`: best decoder of `codec` in 4:2:0 SDR; on failure tries the next.
- `open_format(codec, format)`: best decoder supporting `format`. Outside 4:2:0 SDR the image comes
  out on the CPU even if it was asked on the window's device: zero-copy import is NV12 only.
- `open_stream(codec, format, hint)`: like `open_format`, with stream knowledge (`CodecSelected`):
  MediaCodec is configured to that size and rate; others ignore it. A non-software decoder that
  fails triggers `Capabilities::forget_cache` (as encoders do). No candidate →
  `Unsupported("no {codec} decoder in {format} available")`, else the last error. MediaCodec opens
  with the set's components supporting `format`; without them `DecoderUnavailable(MediaCodec)`.

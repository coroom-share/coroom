# coroom-codec: mediacodec, mediacodec::info, mediacodec::info::params, mediacodec::surface, mediacodec::surface::frame

## mediacodec

Hardware decoding with Android MediaCodec straight to the `Surface` of the video view (feature
`mediacodec`).

The lowest-latency path on Android: MediaCodec decodes into the `Surface` of the `SurfaceView` (no copy to
the CPU, compositor overlay plane) and presentation releases each frame to the display with
`AMediaCodec_releaseOutputBuffer(render = true)` or `releaseOutputBufferAtTime` (`SurfaceFrame::present`,
`SurfaceFrame::present_at`).

- `info`: what the app reports about each `MediaCodecList` decoder (`AndroidDecoderInfo`), the choice of
  the ones announced, and the configuration parameters (documented keys only: `low-latency`,
  `priority`, `operating-rate`).
- `surface`: `SurfaceSlot`, the surface holder the app updates (rotations, background), and
  `SurfaceFrame`, the frame the decoder delivers.
- `decoder` (private): the platform-independent decoder state machine, tested on the development machine
  with a fake codec; the output wait is described there.
- `android` (private, `target_os = "android"` only): the thin layer over the `ndk` crate.
- Off Android, `decoder` is only used by the tests (fake codec), hence `allow(dead_code)` there.

For the session: `crate::DecoderSet::android` with the app's list and the surface slot announces only what
the phone decodes in hardware (`crate::DecoderSet::limits` gives up to which size and rate) and opens these
decoders with `crate::DecoderSet::open_format` or `open_stream` like any other.

Re-exports: `OUTPUT_WAIT_LIMIT`, `PIPELINE_EVIDENCE`, `AndroidChoice`, `AndroidDecoderInfo`,
`codec_from_mime`, `mime`, `OutputSurface`, `PresentOutcome`, `SurfaceFrame`, `SurfaceSlot`.

| `AndroidSetup` | What `DecoderSet::android` keeps to open decoders. |
|---|---|
| `new(decoders, slot)` | Chooses among `decoders` (`info::choose`) the ones used with the surface of `slot`. |
| `choices()` | Chosen components per codec. |
| `slot()` | The surface slot. |
| `codecs()` | Codecs it decodes, preferred first. |
| `supports(codec, format)` | Whether any component of `codec` decodes `format`. |
| `limits_for(codec)` | Up to which size and rate `codec` decodes. |
| `limits_among(codecs)` | What can be announced whatever codec the host picks among `codecs`: the minimum of each limit (the `Capabilities` message carries one size and rate). `None` for an empty list. |
| `open(codec, format, hint)` | Opens the decoder with the first component that supports `format` and opens (on failure, the next one). No choice for the codec: `DecoderUnavailable(MediaCodec)`; no component supports the format: `Unsupported("no MediaCodec decoder for <codec> supports <format>")`; otherwise the last open error. Off Android every open fails with `DecoderUnavailable(MediaCodec)`. |

## mediacodec::info

What the Android app reports about each `MediaCodecList` decoder, the choice of the announced ones and
their configuration parameters. The app (Kotlin) walks `MediaCodecList(REGULAR_CODECS)` and sends one
`AndroidDecoderInfo` per video decoder and MIME type with what the platform itself says (`MediaCodecInfo`,
`CodecCapabilities`, `VideoCapabilities`): nothing is inferred from the component or vendor name.

| Item | Meaning |
|---|---|
| `MIME_H264` / `MIME_HEVC` / `MIME_AV1` | `video/avc`, `video/hevc`, `video/av01` (`MediaFormat.MIMETYPE_VIDEO_*`). |
| `mime(codec)` | MIME type of a codec. |
| `codec_from_mime(mime)` | Codec of a MIME type, case-insensitive and trimmed; `None` if coroom does not use it. |

`AndroidDecoderInfo` (serde; fields with defaults may be missing from the app's JSON):

| Field | Source / meaning |
|---|---|
| `name` | `MediaCodecInfo.getName()`, used with `AMediaCodec_createCodecByName`. Aliases (`isAlias()`) need not be sent. |
| `mime` | `video/avc`, `video/hevc`, `video/av01`. |
| `hardware` | `isHardwareAccelerated()` (Android 10). Only hardware decoders are announced. |
| `secure_required` (default) | `isFeatureRequired(FEATURE_SecurePlayback)`: decodes only to protected surfaces, useless for coroom. |
| `low_latency` (default) | `isFeatureSupported(FEATURE_LowLatency)` (Android 11): delivers each frame as soon as decoded when configured with `low-latency`. |
| `adaptive_playback` (default) | `FEATURE_AdaptivePlayback`: changes resolution on the fly without reconfiguring (up to `max-width × max-height`). |
| `max_width`, `max_height` | Largest size, a pair `isSizeSupported` accepts (`VideoCapabilities`). |
| `max_fps` | `getSupportedFrameRatesFor(w, h).getUpper()` at the max size. |
| `achievable_fps` (default) | `getAchievableFrameRatesFor(w, h).getUpper()` (vendor-measured, CTS-checked), if published; wins over `max_fps` when lower. |
| `main10` (default) | Supports a 10-bit 4:2:0 profile (`HEVCProfileMain10`, `AV1ProfileMain10`, …): HDR10. |
| `yuv444` (default) | Supports an 8-bit 4:4:4 profile (`AVCProfileHigh444`, `HEVCProfileMain444`, …; rare). |

Methods: `codec()`; `fps_at_max()` = supported rate, or the measured one if lower (truncated: 59.94
measured is not 60; non-finite or < 1 measurements are ignored); `limits()` at max size; `supports(format)`
= the `decoder_supports` table for MediaCodec and, for non-default formats, the announced profiles
(`yuv444` for 4:4:4, `main10` for 4:2:0 HDR). Private `usable()`: hardware, not secure-only, a coroom codec,
a non-blank name without NUL (the NDK accepts it), size ≥ 2×2 and a rate ≥ 1.

`AndroidChoice { codec, components }`: components preferred first (the first is the announced one);
`limits()` = the preferred component's (default if none); `supports(format)` = any component.

`choose(decoders)`: per codec in `Codec::PREFERENCE` order, the usable decoders, no repeated names (the
first wins), and within each codec first those announcing `FEATURE_LowLatency`, then the `MediaCodecList`
order (the platform preference; stable sort). A codec with none is left out.

## mediacodec::info::params

Re-exported from `info` (paths `mediacodec::info::*` unchanged).

| Item | Meaning |
|---|---|
| `ParamValue::{I32, F32, Str}` | `AMediaFormat_setInt32` / `setFloat` / `setString`. |
| `KEY_MIME`, `KEY_WIDTH`, `KEY_HEIGHT` | `mime`, `width`, `height`. |
| `KEY_MAX_WIDTH`, `KEY_MAX_HEIGHT` | `max-width`, `max-height`: adaptive playback bound. |
| `KEY_PRIORITY` | `priority` (Android 6): 0 is real time. |
| `KEY_LOW_LATENCY` | `low-latency` (Android 11): 1 to deliver each frame as soon as decoded. |
| `KEY_OPERATING_RATE` | `operating-rate` (Android 6): frames per second to sustain. |
| `KEY_MAX_INPUT_SIZE` | `max-input-size`: input buffer bytes. |
| `KEY_CROP_LEFT`, `KEY_CROP_TOP`, `KEY_CROP_RIGHT`, `KEY_CROP_BOTTOM` | `crop-left`, `crop-top`, `crop-right`, `crop-bottom`: output format visible area; right and bottom inclusive (test `mediacodec::info::crop_keys_match_the_media_format_names`). |
| `FormatParams` | `AMediaCodec_configure` parameters in insertion order: `set` (insert or replace), `get`, `i32`, `iter`, `size()` (`width × height`). |

`format_params(info, codec, hint, max_input)`: lowest-latency parameters with documented `MediaFormat` keys
only (no vendor keys):
- `width × height`: the stream size if known (`hint`, from `CodecSelected`, ≥ 2×2, capped at the
  component max), else the component max (the stream carries its own in the sequence header and the
  output format reports it; the decoder only allocates with it).
- `max-width × max-height`: component max, only with `FEATURE_AdaptivePlayback`.
- `priority` = 0 (real time) always.
- `low-latency` = 1 if the component announces `FEATURE_LowLatency`: without it many decoders hold frames
  until more input arrives.
- `operating-rate` = stream fps if known (capped at what it supports): with real-time priority the decoder
  adjusts its clocks to sustain that rate. Never inflated above the stream (that would be an
  undocumented trick).
- `max-input-size`: only after an access unit did not fit in the default buffer (`max_input`, measured; see
  `MediaCodecDecoder::reset`).

`grown_input_size(needed)`: next power of two, so a slightly larger intra than the failed one fits without
reconfiguring again (grows at most to twice the measured size); saturates at `needed`.

## mediacodec::surface

The video view `Surface` and the frames MediaCodec leaves in it.

- `OutputSurface`: the `SurfaceView`'s `Surface` (on Android its `ANativeWindow`). `new(window)` and
  `window()` on Android (the app gets the window with `ANativeWindow_fromSurface`, `NativeWindow::from_surface`
  in `ndk`); off Android it exists only in tests as an identity without window (`fake(id)`).
- `SurfaceUser` (crate): who uses the slot's surface (open decoders). `surface_changed(None)` means there is
  none: stop using the previous one **before returning**, the app destroys it as soon as
  `surfaceDestroyed` returns.
- `SurfaceSlot`: shared holder of the video view surface, updated by the app. From Kotlin
  (`SurfaceHolder.Callback`): `set` in `surfaceCreated` (and in `surfaceChanged` if the `Surface` is a
  different one), `clear` **inside** `surfaceDestroyed` (returns once no decoder uses it). Rotating with the
  same `Surface` does nothing: the view size does not matter to the decoder. Lock order: the slot lock
  always before the decoder lock.
  - `set(surface)`: open decoders switch to it (`AMediaCodec_setOutputSurface`, no codec recreation); users
    told once per change; marks visible.
  - `clear()`: frames are released without drawing from now on and decoders move to the off-screen
    placeholder before returning.
  - `surface()`, `is_visible()` (lock-free atomic read for presentation), `same(other)` (same holder).
  - `attach_with(f)` (crate): runs `f` with the current surface under the slot lock; the returned user is
    registered (weakly) for changes. `with_surface(f)` (crate): same, without registering.
  - Dead users are forgotten on each notification.

## mediacodec::surface::frame

- `Release` (crate): `Discard` (`releaseOutputBuffer(render = false)`), `Render` (`render = true`, the
  compositor takes it at the next vsync), `RenderAt(ns)` (`releaseOutputBufferAtTime`, `CLOCK_MONOTONIC`
  nanoseconds, the clock of `System.nanoTime()` and `Choreographer`; vsync at that instant or the next).
- `PresentOutcome`: `Shown`; `Hidden` (no on-screen surface, app in background: released without drawing);
  `Discarded` (on purpose); `Stale` (the buffer is no longer ours: the decoder was flushed or closed after
  delivering it, or the frame was already released); `Failed(msg)` (MediaCodec error). `shown()`.
- `OutputOwner` (crate): owner of output buffers (the decoder); `release(index, generation, how)`.
- `SurfaceFrame`: an output buffer already decoded into the surface, pending release. Released exactly
  once (atomic flag); later calls return `Stale`. If nobody releases it, dropping the last `Arc` returns it
  to the decoder undrawn: a dropped frame never starves the codec of buffers.
  - `present()`: to the screen as soon as possible (lowest latency); without an on-screen surface, released
    undrawn (`Hidden`).
  - `present_at(monotonic_ns)`: for the vsync of that `CLOCK_MONOTONIC` time (`System.nanoTime()`,
    `Choreographer.FrameCallback`) or the next; Android requires it within one second of now.
  - `discard()`, `size()` (visible size), `pts_us()` (timestamp the input was queued with, µs),
    `decoded_at()`, `is_released()`.

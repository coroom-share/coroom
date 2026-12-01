# coroom-codec: openh264

## openh264

Software H.264 with Cisco OpenH264 (crate `openh264`, library built from source, BSD-2-Clause).
It is the software fallback of `docs/development/architecture-stack.md` and the encoder of the local latency test.
Baseline profile (no B-frames), real-time screen-content mode, bitrate rate control, no periodic
intra (only on request) and SPS/PPS before every IDR. Each frame comes out as a single
`EncodedSlice` with the complete Annex B stream; real slice splitting is done by hardware encoders.
Private submodules `openh264::encoder` and `openh264::decoder`; the types are re-exported.

- `requires_nasm` (x86/x86_64 only): OpenH264 is built with its SSE2/AVX2 assembly only if NASM is
  found; otherwise `openh264-sys2` silently disables it and encoding/decoding is several times
  slower (in CI, 60 ms per 720p frame instead of 8). Referencing a symbol that exists only with the
  assembly (`WelsSampleSad16x16_sse2`, 16×16 SAD in `codec/common/x86/satd_sad.asm`) through a
  `#[used]` static makes linking fail without NASM instead of silently continuing. If the link
  says it is missing, install NASM and rebuild.
- Constants: `NAL_IDR = 5` (H.264 §7.4.1.2.3); `MAX_THREADS = 4` (OpenH264 does not scale further
  at these sizes); `MAX_SLICE_BYTES = 16 000`.
- `contains_idr(annex_b)`: whether an Annex B stream contains an IDR slice (`nal_units` yields each
  NAL with its start code in front).
- Encoder settings: `ScreenContentRealTime`, `RateControlMode::Bitrate`; `skip_frames(true)`
  because OpenH264 only honours the bitrate if it may skip frames (a skip comes out as `encode`
  without slices, counted as a drop by the pipeline); threads = min(available parallelism, 4),
  slices limited by size (`max_slice_len`), which only helps with several slices and also spreads
  the load of big intras (local test 1080p on 4 cores: p95 encode from about 33 ms to about 19 ms);
  constant SPS/PPS ids; intra period 0; low complexity; adaptive quantization off and scene-change
  detection on (OpenH264 does not support AQ in screen content and requires scene-change detection
  in that mode); background detection off; VUI BT.709 limited range like the conversion.

### OpenH264Encoder

`OpenH264Encoder::new()` / `Default`: unconfigured; `configure` must be called before encoding.

- `configure` errors (`Unsupported`): codec not H.264 (`OpenH264 only encodes H.264, not …`); zero
  or odd size (`OpenH264 needs an even, non-zero size, not W×H`); above 3840×2160 in either
  orientation (`OpenH264 supports up to 3840×2160, not W×H`); zero fps or bitrate (`fps and bitrate
  must be greater than zero`); format other than 4:2:0 SDR 8-bit (`OpenH264 only encodes 8-bit
  4:2:0 SDR, not …`).
- `set_bitrate`: the `openh264` crate does not expose `ENCODER_OPTION_BITRATE` without `unsafe`
  (its `raw_api` is an `unsafe` function), so the encoder is rebuilt with the new bitrate and the
  next frame is intra. Acceptable for the local test; continuous rate control uses hardware
  encoders, which change it live. Errors: not configured (`the encoder is not configured`), zero
  (`the bitrate must be greater than zero`). Same bitrate is a no-op.
- `encode`: accepts BGRA (converted into a scratch I420 buffer) or I420 in CPU memory with an even
  size (`OpenH264 needs an even size, not W×H`; `OpenH264 does not accept …; deliver BGRA or I420
  in CPU memory`). Resolution cap: what does not fit `coroom_proto::video::fit` is reduced with
  libswscale (`ffmpeg::scale::I420Reducer`, BGRA or I420 → smaller I420 in one step, measured in
  `cpu_scale`); without feature `ffmpeg` there is nothing to reduce with and the cap is not
  applied. A short buffer is `I420 buffer of N bytes too short for W×H`. Skipped/invalid frames
  and empty output → no slices. `keyframe` = `contains_idr`. `output_size` = last delivered size.

Tests: `api::openh264::keyframes_on_request_and_bitrate_changes`,
`api::openh264::i420_input_is_accepted`, `api::openh264::bad_configurations_are_rejected`.

### OpenH264Decoder

`OpenH264Decoder::new()` (error if OpenH264 fails). `decode` concatenates the slices, decodes, and
copies the three planes into a compact I420 `RawFrame` (SDR). Errors (`Backend`): `OpenH264 returned a plane
shorter than its size`, `image size out of range`, `OpenH264 returned incomplete planes`. `reset`
creates a fresh decoder; it only fails if OpenH264 has no memory, in which case the old one is kept
and the next intra resynchronizes anyway.

Test: `api::openh264::thirty_frames_round_trip_with_good_luma_psnr` (encoder and decoder).

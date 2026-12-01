# coroom-codec: ffmpeg::encoder

## ffmpeg::encoder

FFmpeg video encoder (`FfmpegEncoder`) with low-latency options per backend.

Zero-copy path:
- A capture GPU image (`GpuImage::DmaBuf` on Linux, `GpuImage::D3D11` on Windows) enters through
  `ffmpeg::import` without touching the CPU; the encoder is opened on the import's hw frames. If
  that fails (or no import exists for the backend), the image is downloaded to the CPU and follows
  the copying path; those copies are counted in `Encoder::cpu_copies`.
- Through the pipeline (`Encoder::encode_into`) the packet is copied once, whole, into the caller's
  buffer; `Encoder::encode` additionally splits it into its real slices (`crate::slices`).
- No backend repaints on its own (intra-refresh off): infinite GOP, IDR only at start or when the
  guest asks for one; with a still image only differences travel.

Resolution cap: `EncoderConfig.width × height` is a maximum. Screen capture brings its own size and
the encoder reopens at each frame's size **reduced to what fits** (`coroom_proto::video::fit`). On
the zero-copy path the reduction runs in the same GPU filter as the format conversion
(`ffmpeg::import`); on the CPU path libswscale reduces and converts in one pass (`ffmpeg::scale`).
The cap is stored apart from the open size, so it still applies to the next source.

Module layout: `encoder.rs` (types, re-exports), `options` / `backend_options` (option lists),
`rate` (QP floors, ceiling control constants), `rate_control` (`RateControl`), `lifecycle`
(`new`, accessors, `Drop`), `open` (open/reopen), `submit` (CPU path), `gpu_path` (zero-copy path),
`fill` / `convert` / `convert::ten_bit` (CPU frame filling), `drain` (packet collection),
`ceiling` (bitrate changes and ceiling watch), `encoder_impl` (`Encoder` trait).


## ffmpeg::encoder (continued)

### Constants (private)

| Name | Value | Meaning |
|---|---|---|
| `LONG_GOP` | 32 767 | "Infinite" GOP: intra only on request or at start. Fits QSV's 16 bits; over nine minutes at 60 fps. |
| `OUTPUT_WAIT_FRAMES` | 3 | Max wait for the packet of the frame just submitted, in frame periods (SVT-AV1 encodes on its own threads and delivers asynchronously). |
| `OUTPUT_WAIT_MIN` | 50 ms | Minimum packet wait even at high fps. |
| `OUTPUT_POLL` | 200 µs | Sleep between output polls after `OUTPUT_SPIN`. |
| `OUTPUT_SPIN` | 4 ms on Windows, 0 elsewhere | Time polling without sleeping (`yield_now`). On Windows a 200 µs sleep lasts one system tick (1 ms with `timeBeginPeriod`, 15.6 ms if the system ignores it with the window hidden/minimised); NVENC/QSV deliver in 1–3 ms, so each extra sleep costs a frame at 60 fps. Past this, sleep (slow encoders such as SVT-AV1 on a weak machine) to not burn a core. On Linux `nanosleep` wakes with tens of µs of error, so it sleeps from the start. |

### Public constants

| Name | Value | Meaning |
|---|---|---|
| `SVT_MIN_VBV_MS` | 20 | Minimum VBV SVT-AV1 accepts, in ms ("The maximum buffer size must be between [20, 10000]"). |
| `CAPPED_MIN_QP` | 20 | QP floor for H.264 and HEVC. |
| `CAPPED_MIN_QP_AV1` | 80 | AV1 `qindex` floor on hardware. |
| `CAPPED_MIN_QP_AV1_GENERIC` | 60 | AV1 `qindex` floor on Vulkan Video and VA-API, which take it from FFmpeg's generic `qmin` (max 69). |
| `CAPPED_MIN_QP_AV1_SVT` | 14 | SVT-AV1 QP floor. |
| `CAPPED_QUALITY` | 20 | VA-API QVBR quality with ceiling, 1 (best) to 51, like the H.264/HEVC QP floor; rises with the per-frame trim (`qvbr_quality`). |
| `PER_FRAME_SETTLE` | 2 | Frames the per-frame control waits after a trim before looking again (the first after reopening is intra and the controller needs one more to settle). |
| `CEILING_TOLERANCE` | 1.1 | Times the budget a capped encoder may spend before it counts as not respecting it: in one second, more than this times the target; or more than `LATE_FRAME_SHARE` of its (non-intra) frames above this times one interval's share. Then the target passed to it drops (down to `MIN_CEILING_TRIM` of the requested one) until frames fit. `calibrate::PEAK_TOLERANCE` must equal it. |
| `LATE_FRAME_SHARE` | 0.1 | Share of a second's frames that may exceed one interval's budget. |
| `MIN_CEILING_TRIM` | 0.25 | Lowest fraction of the requested target passed to an encoder that ignores the ceiling. |
| `CEILING_RECOVER_SECONDS` | 2 | Consecutive seconds of frames fitting with room (`CEILING_RECOVER_ROOM`) before the trimmed target is restored. |
| `CEILING_RECOVER_ROOM` | 0.5 | Fraction of the requested ceiling below which the target goes back to the requested one in one step. Every bitrate change costs an intra on all backends (VA-API, Vulkan Video, AMF and SVT-AV1 reopen; NVENC reconfigures with an IDR, see `supports_live_bitrate`), so it is not restored in steps. FFmpeg 8.1 does not allow changing rate control on the fly in VA-API (global parameters only go with IDRs and are computed at open) nor in Vulkan (`vkCmdControlVideoCodingKHR` only at session start). |


## ffmpeg::encoder (continued)

### Functions

- `vbv_buffer_bits(bitrate_kbps, fps, backend) -> u64`: VBV size in bits = what fits in **one**
  frame interval (min 1). Set at open and again on every bitrate change (`Encoder::set_bitrate`):
  a buffer computed with the start bitrate left the intra at that size even after the target fell
  to a quarter. SVT-AV1 rejects less than `SVT_MIN_VBV_MS`: for it, the larger of the two.
- `low_latency_options(codec, backend, config)`: options as `avcodec_open2` accepts them (generic
  `AVCodecContext` ones and private encoder ones), in `RateMode::Constant`. Checked against each
  FFmpeg 8.1 encoder's help (`ffmpeg -h encoder=…`) and, for those absent in the dev build (AMF),
  against its source; test `low_latency_options_exist` rechecks with `av_opt_find`.
  Common: CBR (`b` = `maxrate`) with a **one-frame** VBV (no frame, intra included, weighs much
  more than what the link carries in one interval; with three, an intra after a scene change came
  out with three frames' worth of bits and filled the path's queue), `bf=0`, `refs=1`,
  `g=LONG_GOP`, colour VUI (`color_options`), profile (`profile_option`) and `slices` when more
  than one is asked (never for SVT-AV1: its tiles are not independent units of the stream).
  - **SVT-AV1**: `preset` 11 (up to 720p) or 12; `svtav1-params` = `pred-struct=1:rc=2:rtc=1:lookahead=0:scd=0`
    (low-latency structure, CBR, real-time, no lookahead, no scene-change detection), plus
    `:min-qp=N` when capped. No intra-refresh; intras on request (`pred-struct=1` allows forcing
    them on any frame).
  - **NVENC**: `preset=p1`, `tune=ull`, `rc=cbr`, `zerolatency=1`, `delay=0`, `rc-lookahead=0`,
    `forced-idr=1`, `intra-refresh=0`, `no-scenecut=1`.
  - **AMF**: `usage=ultralowlatency`, `rc=cbr`, `latency=1` (AV1: `lowest_latency`),
    `preencode=0`, `async_depth=1`, `forced_idr=1`, H.264 `intra_refresh_mb=0` (-1 keeps the
    driver's value: explicit off).
  - **QSV**: `preset=veryfast`, `async_depth=1`, `low_delay_brc=1`, `forced_idr=1`; H.264/HEVC
    also `scenario=remotegaming`, `int_ref_type=none` (-1 keeps the runtime's value).
  - **VA-API**: `rc_mode=CBR`, `async_depth=1`. FFmpeg 8.1 exposes no intra-refresh on VA-API.
  - **Vulkan Video**: `rc_mode=cbr`, `tune=ull`, `usage=stream`, `content=rendered`,
    `async_depth=1`. FFmpeg 8.1 exposes no intra-refresh on Vulkan.
- `low_latency_options_with(codec, backend, config, mode)`: same with rate mode `mode`; capped
  only where `supports_capped`. With `RateMode::Capped` (the default) each spends what the image
  needs with the target as ceiling (see `supports_capped`). Keys are unique; later settings replace
  earlier values in place.
- `min_qp(codec, backend)`: Capped QP floor; below it the image no longer improves visibly. Scales:
  H.264/HEVC 0–51; AV1 `qindex` 0–255 on NVENC, 0–63 on SVT-AV1. AV1: SVT → 14,
  Vulkan/VA-API → 60, other → 80; H.264/HEVC → 20.
- `max_qp(codec)`: top of the scale (AV1 255, else 51), paired with the floor.
- `supports_capped(backend)`: always true. How (options checked in FFmpeg 8.1 code):
  - NVENC: `rc=vbr`, `b` = `maxrate` (target), `qmin`/`qmax`. FFmpeg only passes the floor to NVENC
    in VBR and only with a QP ceiling too.
  - SVT-AV1: real-time CBR with `min-qp`.
  - AMF: CBR without filler (`filler_data=0`), floor via `qmin`/`qmax` on H.264 (`h264_amf` takes
    the generic ones), `min_qp_i`/`min_qp_p`/`max_qp_i`/`max_qp_p` on HEVC and AV1. With a still
    image the floor stops before the target and no filler is added.
  - Vulkan Video: CBR with `qmin` (→ `minQp`/`minQIndex`) on AV1 and H.264 (Vulkan has no filler;
    AV1 keeps the encoder's `qmax` 255, H.264 also gets `qmax`); HEVC: `rc_mode=vbr` with average
    at half the ceiling plus per-frame control (some drivers ignore the HEVC QP floor and spend as
    in CBR).
  - VA-API: QVBR (`rc_mode=QVBR`, `global_quality=CAPPED_QUALITY`, `max_frame_size` = one frame's
    VBV in bytes) plus per-frame control, which also raises quality (`qvbr_quality`). In CBR some
    drivers ignore `min_qp` and fill up to the target; in QVBR some ignore `maxrate` at peaks.
  - QSV: H.264/HEVC CBR without filler (`strict=-1` removes NAL HRD conformance) with
    `min_qp_i`/`min_qp_p`; AV1 (`av1_qsv` does not pass the floor to the runtime) VBR with average
    at half the ceiling (QSV picks VBR when `maxrate` > `b`).
  If a driver ignores the ceiling, `FfmpegEncoder` lowers its target until frames fit
  (`CEILING_TOLERANCE`); it never falls back to constant rate for that. Only if it does not open
  with these options does it open without a floor.
- `per_frame_ceiling(codec, backend)`: true for VA-API (any codec) and Vulkan Video HEVC — modes
  where the controller may ignore `maxrate`: a non-intra frame over one interval's budget lowers the
  target before the next frame (not only at the end of each second).
- `qvbr_quality(trim)`: QVBR quality with the target trimmed to `trim`: `CAPPED_QUALITY` + 6 per
  halving (half the bits on H.264/HEVC), trim clamped to `[MIN_CEILING_TRIM, 1]`, max 51. In QVBR
  the controller follows quality, so lowering only `maxrate` is not enough.
- `color_options(format)`: VUI (H.264/HEVC) or sequence header (AV1) colour: SDR → BT.709 limited
  range (`tv`, `bt709` ×3); HDR → BT.2020 non-constant luminance with PQ (SMPTE ST 2084).
- `profile_option(codec, backend, format)`: `None` for SVT-AV1 (derives it from the pixel format)
  and the default cases; 4:4:4 → `high444p` (H.264 High 4:4:4 Predictive), `rext` (HEVC),
  `high` (AV1, Vulkan only); HDR 4:2:0 HEVC → `main10`. AV1 main already supports 10 bits.
- `software_format(backend, format)`: CPU pixel format fed to the encoder (or GPU pool):
  SVT-AV1 `yuv420p` / `yuv420p10le` (HDR); HDR 4:2:0 → `p010le`; Vulkan 4:4:4 → `nv24`;
  other 4:4:4 → `yuv444p`; else `nv12`.
- `supports_live_bitrate(backend)`: NVENC (next frame, if the GPU reports
  `NV_ENC_CAPS_SUPPORT_DYN_BITRATE_CHANGE`) and QSV (`MFXVideoENCODE_Reset`) take a new bitrate
  without reopening; SVT-AV1, AMF, VA-API and Vulkan read it only at open. Not reopening does not
  mean no intra: FFmpeg 8.1 reconfigures NVENC with `resetEncoder` and `forceIDR`
  (`reconfig_encoder` in `nvenc.c`), so every change is an IDR. Hence no backend reports live
  bitrate (`Encoder::live_bitrate` false) and the session spaces changes equally for all.
- `next_trim(trim, fits, window, budget)` (private): trim after one measured second (`budget` bytes
  per interval at the requested target) → `(trim, consecutive fitting seconds)`. If it spent more
  than `CEILING_TOLERANCE` times its share, or more than `LATE_FRAME_SHARE` of frames were late,
  trim drops in proportion (at least 10 %, down to `MIN_CEILING_TRIM`); if it fitted with room
  (no late frames, under `CEILING_RECOVER_ROOM`) for `CEILING_RECOVER_SECONDS` seconds, back to 1 in
  one step (each step costs an intra). Otherwise unchanged and the fit count resets.
- `CeilingWindow` (private): the current second: bytes, frames, late (non-intra frames over one
  interval's budget), largest frame.


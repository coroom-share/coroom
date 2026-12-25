# coroom-codec

Crate description (Cargo.toml): video encoding and decoding for coroom behind the `Encoder` and
`Decoder` traits.

## overview

Video codecs of coroom. Defines the `Encoder` and `Decoder` traits (`docs/development/architecture-stack.md`).
The main path is **Vulkan Video** through FFmpeg 8 `hwcontext_vulkan` (`h264_vulkan`,
`hevc_vulkan`, `av1_vulkan`), with vendor fallbacks (NVENC/NVDEC, AMF, QSV, VAAPI) and software
fallbacks (SVT-AV1, dav1d, openh264). The encoder works in low latency: no B-frames, one reference,
CBR, infinite GOP (intra only on request, no intra refresh) and several slices per frame so each
slice is sent as soon as it is produced.

Modules:

| module | purpose |
|---|---|
| `openh264` | software H.264, always compiled |
| `color` | color space and stream format (`VideoFormat`: BT.709 SDR or BT.2020 PQ, 4:2:0 or 4:4:4) and transfer functions (sRGB, PQ, tone mapping) |
| `convert` | color conversion BGRA → I420 / NV12 / I444 / NV24 (BT.709 limited range) and, with HDR, BGRA or float RGBA → P010 (BT.2020 PQ) |
| `ffmpeg` (feature `ffmpeg`, default) | FFmpeg 8 software encoders/decoders (SVT-AV1, dav1d, FFmpeg `h264` and `hevc`) and hardware ones (Vulkan Video, NVENC/NVDEC, AMF, QSV, VAAPI, D3D11VA/D3D12VA), with CPU copy or zero copy (`gpu`) |
| `caps` | probing of what really works on this machine (`Capabilities::probe`) |
| `select` | `EncoderSet` and `DecoderSet`, which open the best available backend of a codec |
| `gpu` | GPU images that go through the pipeline without CPU copies (DMA-BUF and D3D11 textures at the encoder input, Vulkan images at the decoder output) |
| `slices` | split of each packet into its real slices (NAL or OBU) |
| `pool` | image buffers reused between frames (`BufferPool`) so the decoder CPU output does not allocate per frame |
| `picture` | pictures of the chat, still and animated: preparing them without metadata, reading and playing received ones, previews |
| `mediacodec` (feature `mediacodec`, Android guest) | hardware decoding with MediaCodec straight to the `Surface` of the video view, no CPU copies |

Private root submodules (code layout only; everything is re-exported at the crate root, public
paths unchanged): `codecs` (`Codec`, labels), `backend` (`Backend`, `DecoderBackend`), `frame`
(`PixelFormat`, `RawFrame`), `error` (`CodecError`), `traits` (`Encoder`, `Decoder`,
`EncoderConfig`, `RateMode`, `EncodedFrame`, `EncodedSlice`, `CpuScale`).

- `DEFAULT_SLICES = 4`: slices per frame the session asks the encoders for.

### Features (Cargo.toml)

- `ffmpeg` (default) = `rsmpeg` + `ash`: FFmpeg (SVT-AV1, dav1d, Vulkan Video, NVENC/NVDEC, AMF,
  QSV, VAAPI). Without it only OpenH264 remains.
- `mediacodec` = `ndk`: Android MediaCodec, hardware decoding straight to the `Surface` of the
  video view. On the development machine only the platform-independent part compiles (decoder
  choice, parameters, buffer accounting and waits), with its tests; the NDK layer only exists with
  `target_os = "android"`.

### Dependencies rationale (Cargo.toml)

- `coroom-proto`: `video::fit`, the encoder resolution cap with the same rule as capture and
  session.
- `image`, `png`, `gif`: chat pictures (`picture`): decoding PNG, JPEG and WebP sources, JPEG encoding,
  PNG encoding row by row, which stops as soon as the file is too large, and animations frame by frame.
  The `gif` feature of `image` stays off: it only gives composed frames, and a rebuild needs the indices.
- `moxcms`: colour profiles of chat pictures to sRGB (`picture::colour`). `image` already brings it.
- `serde` / `serde_json`: JSON cache of the encoder calibration (`calibrate`) and of the probe.
- `libc` (Linux): `dlopen` of libva to check that the system libva has what FFmpeg 8.1 links
  (≥ 2.21) before opening VA-API, instead of aborting inside its implib.
- `ndk` (Android, optional, `media`, `nativewindow`, `api-level-28`): NDK MediaCodec. API level 28
  (Android 9) is the minimum for what the layer uses: `AMediaCodec_setAsyncNotifyCallback` (28),
  the only route of the safe `ndk` 0.9 API that yields buffer indices (without them an output
  buffer cannot be released from the presentation thread), and `AImageReader_newWithUsage` (26)
  for the headless fallback surface. `low-latency` (`KEY_LOW_LATENCY`, Android 11) does not
  require raising the level: it is a `MediaFormat` string key set only when the codec advertises
  `FEATURE_LowLatency` (which does not exist before Android 11 either).
- `windows` (Windows): D3D11 capture textures and their import into FFmpeg hw frames; the probe
  fingerprint (`ffmpeg::fingerprint`) enumerates adapters through DXGI and reads the registry.

## Modules

- [types](codec/types.md): `Codec`, `Backend, DecoderBackend`, `EncoderConfig, RateMode, Encoder, Decoder`, `CodecError`, `PixelFormat, RawFrame`
- [frames](codec/frames.md): `color`, `gpu`, `pool`, `slices`
- [frames-2](codec/frames-2.md): `openh264`
- [select](codec/select.md): `caps`
- [select-2](codec/select-2.md): `select`
- [tests](codec/tests.md): `build`, `tests`, `Tests`
- [encoder](codec/encoder.md): `ffmpeg::encoder`
- [encoder-2](codec/encoder-2.md): `ffmpeg::encoder`, `ffmpeg::filter`, `ffmpeg::hw`
- [ffmpeg](codec/ffmpeg.md): `ffmpeg`, `ffmpeg::logging`, `ffmpeg::names`, `ffmpeg::device`, `ffmpeg::error`, `ffmpeg::vulkan`
- [decoder](codec/decoder.md): `ffmpeg::decoder`
- [probe](codec/probe.md): `ffmpeg::probe`, `ffmpeg::probe_child`
- [calibrate](codec/calibrate.md): `calibrate`
- [import](codec/import.md): `ffmpeg::import`, `ffmpeg::import::chain`, `ffmpeg::import::importer`, `ffmpeg::import::importer::dmabuf`, `ffmpeg::import::importer::texture`, `ffmpeg::import::cache`, `ffmpeg::import::drm`, `ffmpeg::import::d3d11`
- [fingerprint](codec/fingerprint.md): `ffmpeg::fingerprint`, `ffmpeg::fingerprint::text`, `ffmpeg::fingerprint::linux`, `ffmpeg::fingerprint::windows`, `ffmpeg::fingerprint::windows::registry`, `ffmpeg::scale`, `ffmpeg::scale::reducer`, `ffmpeg::scale::view`
- [convert](codec/convert.md): `convert`, `convert::sdr`, `convert::hdr`, `convert::pq`, `convert::band`, `convert::repack`
- [picture](codec/picture.md): `picture`, `picture::limits`, `picture::source`, `picture::weight`, `picture::raster`, `picture::scale`, `picture::colour`, `picture::encode`, `picture::sink`, `picture::preview`, `picture::animation`, `picture::frames`, `picture::film`, `picture::lzw`, `picture::canvas`, `picture::player`, `picture::probe`, `picture::received`
- [mediacodec](codec/mediacodec.md): `mediacodec`, `mediacodec::info`, `mediacodec::info::params`, `mediacodec::surface`, `mediacodec::surface::frame`
- [mediacodec-2](codec/mediacodec-2.md): `mediacodec::decoder`, `mediacodec::decoder::cell`, `mediacodec::decoder::wait`, `mediacodec::decoder::pts`, `mediacodec::decoder::machine`, `mediacodec::decoder::decode`, `mediacodec::android`, `mediacodec::android::events`, `mediacodec::android::ops`

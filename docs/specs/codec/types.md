# coroom-codec: Codec, Backend, DecoderBackend, EncoderConfig, RateMode, Encoder, Decoder, CodecError, PixelFormat, RawFrame

## Codec (`codecs`)

Video codec negotiated between host and guest: `H264` (H.264/AVC), `Hevc` (H.265/HEVC), `Av1`.

- `PREFERENCE = [Av1, Hevc, H264]`: from preferred to fallback, as in `docs/development/architecture-stack.md`.
- `id()`: short command-line name (`h264`, `hevc`, `av1`); `from_id` parses it (ASCII
  case-insensitive), `None` if unknown.
- `Display`: `H.264`, `HEVC`, `AV1`.
- `encoder_label(codec, backend)` / `decoder_label(codec, backend)`: name of the concrete
  implementation (for `doctor` and the overlay). Software: AV1 → `SVT-AV1` / `dav1d`, H.264 →
  `OpenH264` / `OpenH264`, HEVC → `no software encoder` / `FFmpeg hevc`; otherwise the backend
  display name.

## Backend, DecoderBackend (`backend`)

`Backend`: encoder backend, from preferred to fallback: `VulkanVideo` (`h264_vulkan`,
`hevc_vulkan`, `av1_vulkan`, the main path), `Nvenc`, `Amf`, `Qsv` (Intel Quick Sync with oneVPL),
`Vaapi` (Linux), `Software` (SVT-AV1 for AV1, OpenH264 for H.264; HEVC only in hardware).

- `ALL`: all in preference order. `id()`/`from_id`: `vulkan`, `nvenc`, `amf`, `qsv`, `vaapi`,
  `software`. `is_hardware()`: everything except `Software`.
- `encoder_rank()`: position in the encoder preference order of this platform. On Windows NVENC,
  AMF and QSV go before Vulkan Video: vendors maintain them, and Vulkan encoding in their drivers
  still fails (AV1 with corrupt references). Elsewhere the order is `ALL`.
- `Display`: `Vulkan Video`, `NVENC`, `AMF`, `QSV (oneVPL)`, `VA-API`, `software`.

`DecoderBackend`: `MediaCodec` (Android hardware, straight to the view `Surface`; first because on
Android it is the only hardware one and must beat OpenH264; exists on every platform because the
host receives it in the guest capabilities, but only opens with feature `mediacodec`), `Vulkan`,
`Nvdec` (via CUDA), `D3D12va`, `D3D11va` (Windows), `Vaapi` (Linux), `Software` (dav1d for AV1,
OpenH264 for H.264, FFmpeg `hevc` for HEVC).

- `ALL`: preference order; includes `MediaCodec` (7 entries) only with feature `mediacodec`,
  otherwise 6. `id()`: `mediacodec`, `vulkan`, `nvdec`, `d3d12va`, `d3d11va`, `vaapi`, `software`.
- `Display`: `MediaCodec`, `Vulkan Video`, `NVDEC`, `D3D12 Video`, `D3D11 Video`, `VA-API`,
  `software`.

## EncoderConfig, RateMode, Encoder, Decoder (`traits`)

`RateMode`: how the encoder spends the target bitrate. Measured with `tests/rate_modes.rs`
(1080p60, 20 Mbit/s cap, idle desktop, motion and a particle burst): at constant rate NVENC spends
the 20 Mbit/s also with a still screen; capped, 2-3 Mbit/s still (PSNR 45-50 dB, no visible
difference), the same 20 Mbit/s in the burst and equal or smaller peak frames (134-224 KB versus
208-520 KB). On average 6-7 Mbit/s instead of 13-20.

- `Constant`: CBR, always spends the target.
- `Capped` (default): spends what the picture needs up to the target, which acts as a cap with the
  same one-frame buffer, and with a QP floor (more quality than that is not visible). A still
  screen spends little and a peak (particles, a scene change) rises to the cap. All backends have
  it (how: `ffmpeg::encoder::supports_capped`); if a driver overshoots the cap, its target is
  lowered until its frames fit.

`EncoderConfig { codec, width, height, fps, bitrate_kbps, slices, format }`: `width × height` is
the resolution **cap** (the "maximum resolution" setting), not a fixed size, both even. The encoder
opens with it and, when the capture delivers a frame of another size, reopens at that frame's size
reduced to fit the cap (`coroom_proto::video::fit`: same aspect ratio, even sides, never
enlarged). What already fits is encoded as is. `bitrate_kbps` is the initial target in kbit/s;
`format` is chroma, color space and depth.

`EncodedFrame { frame_id, keyframe }`: what `Encoder::encode_into` reports about the compressed
frame left in the buffer; `frame_id` of the first frame if several came out; `keyframe` = intra
(decodable without references).

`EncodedSlice { frame_id, index, count, keyframe, data }`: compressed slice, minimum unit of
sending (index within the frame, total slices of the frame).

`Encoder: Send` (each encoder lives on its pipeline thread):

| method | contract |
|---|---|
| `codec`, `backend` | codec produced, backend used |
| `configure` | configure or reconfigure |
| `set_bitrate` | change the target (rate control calls it every 100 ms); if not supported live (`live_bitrate`), reopens and the next frame is intra |
| `live_bitrate` | whether `set_bitrate` changes bitrate without reopening (no intra). Default `false`: the session then spaces changes out so as not to force an intra each time |
| `request_keyframe` | next frame is intra |
| `repeat_last` | re-encode as intra the last GPU frame the encoder itself keeps (with a still screen the capture delivers none and the session cannot keep the capture GPU image without holding its pool). `None` if none kept: default, and on paths that would hold a capture buffer (DMA-BUF) |
| `encode` | encode one frame, return its slices |
| `encode_into` | encode and leave the complete access unit (slices concatenated, as the decoder receives it) in `out`, cleared first, memory reused. `Ok(None)` if the frame was skipped. Pipeline path; default concatenates the slices of `encode`; backends override it to copy the packet once without splitting |
| `gpu_input` | GPU images accepted without CPU copy; the session asks the capture for them. Default none |
| `cpu_copies` | CPU copies of the image for the last frame (color conversion, upload…); zero-copy path 0. Default 1 |
| `rate_control` | rate control the encoder actually opened with, read back from the encoder (e.g. `CBR 10000 kbit/s, VBV 167 kbit`); `None` if unknown |
| `output_size` | stream size now: last delivered frame reduced to the cap if it did not fit; `None` before the first frame or if unknown |
| `cpu_scale` | CPU reduction of the last frame to fit the cap, with measured cost; `None` if no reduction or if it was on the GPU (zero-copy path, same pass as format conversion, not measured separately) |

`CpuScale { from, to, took }`: capture size, reduced (stream) size, duration (including format
conversion if done in the same pass). `Display`: `W×H → W×H in X.XX ms`.

`Decoder: Send`: `codec`, `backend`, `decode(slices)` (slices of a complete frame → image, I420 or
NV12 compact, if there is one already), `reset` (drop reference state after an unrecoverable
loss), `cpu_copies` (CPU copies for the last frame: GPU download, copy to the output buffer…; 0
with GPU output; default 1).

## CodecError (`error`)

| variant | meaning | Display |
|---|---|---|
| `Unsupported(what)` | backend does not support the codec or configuration | `unsupported configuration: {what}` |
| `GpuImport(what)` | encoder cannot read the capture GPU images (neither zero-copy nor downloading): the capturer must switch to CPU memory and retry | `the encoder cannot read the GPU images of the capture: {what}` |
| `MissingReference` | references missing, an intra frame is needed | `a reference frame is missing` |
| `Backend(what)` | internal backend error | `video backend error: {what}` |
| `BackendUnavailable(b)` | backend absent on this machine or build (no GPU, driver, FFmpeg) | `the {b} encoder is not available on this computer` |
| `DecoderUnavailable(b)` | same for a decoding backend | `the {b} decoder is not available on this computer` |

## PixelFormat, RawFrame (`frame`)

`PixelFormat` (layout of `RawFrame::data`):

| variant | layout |
|---|---|
| `Bgra` | one plane, 4 bytes per pixel B, G, R, A (alpha ignored) |
| `I420` | 8-bit 4:2:0 planar: Y plane `stride × height`, then compact U and V, each `ceil(w/2) × ceil(h/2)` |
| `Nv12` | 8-bit 4:2:0 semi-planar (what almost all hardware decoders output): Y `stride × height`, then compact interleaved UV, `ceil(h/2)` rows of `2 × ceil(w/2)` bytes (U, V, U, V…) |
| `I444` | 8-bit 4:4:4 planar: three full-size planes; Y rows of `stride`, U and V compact (`width` bytes per row) |
| `Nv24` | 8-bit 4:4:4 semi-planar (Vulkan Video input): Y `stride × height`, then compact interleaved UV (`2 × width` per row) |
| `P010` | 10-bit 4:2:0 semi-planar, 16-bit little-endian words with the 10 high bits (HDR): Y `height` rows of `stride` bytes (≥ `2 × width`), compact UV `ceil(h/2)` rows of `4 × ceil(w/2)` bytes |
| `Rgba16F` | half-float RGBA (`f16` LE, 8 bytes/pixel) in linear scRGB: 1.0 = 80 nits, larger values are HDR (WGC and PipeWire HDR capture) |
| `Gpu` | GPU image in `RawFrame::gpu` (DMA-BUF or D3D11 texture at the encoder input, Vulkan image at the decoder output); `data` empty |

`RawFrame { frame_id, width, height, format, stride, data, gpu, color, pool }`: uncompressed frame
in CPU or GPU memory. `stride` = bytes per row of the first plane (I420 chroma planes and NV12 UV
plane are compact). `color` = YUV color space (unused for BGRA/RGBA). `pool` = pool `data` came
from; the consumer returns it with `recycle` (or drops it and the pool allocates another).

- `cpu(id, (w, h), format, stride, data)`: CPU frame, SDR, no pool. `gpu(id, (w, h), image)`:
  `Gpu` format, stride 0, empty data.
- `with_color`, `with_pool`: builder setters. `recycle()`: return `data` to its pool if any; called
  by whoever no longer needs the pixels (presentation, after upload to the GPU).
- `chroma_size(w, h) = (ceil(w/2), ceil(h/2))`; `i420_len` = `w·h + 2·cw·ch` (compact);
  `nv12_len` = same as I420; `i444_len` = `3·w·h`; `p010_len` = `2 × i420_len`.
- `i420_planes`, `nv12_planes`, `i444_planes`, `nv24_planes`, `p010_planes`: plane slices, `None`
  if the format differs, stride is below `width` (P010: `2 × width`) or data is too short.
- `luma()`: Y plane of an 8-bit YUV frame (I420, NV12, I444, NV24); `None` otherwise.

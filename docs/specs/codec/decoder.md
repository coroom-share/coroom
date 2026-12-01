# coroom-codec: ffmpeg::decoder

## ffmpeg::decoder

FFmpeg decoder (`FfmpegDecoder`): software (dav1d, `h264`, `hevc`) or `hwaccel`. Where images end
up is decided by `DecodeOutput`:

- `DecodeOutput::Cpu`: the image goes into a buffer of a `BufferPool` (reused across frames: no
  allocation nor zero fill per frame). From the GPU it is downloaded with
  `av_hwframe_transfer_data` straight into that buffer (one copy: an `AVFrame` whose planes point
  at it, `frame_over`); from a software decoder it is copied into it (one copy). Whoever presents
  the frame returns the buffer with `RawFrame::recycle`.
- `DecodeOutput::Gpu` with the presenter's Vulkan device: with the Vulkan backend FFmpeg decodes on
  that same `VkDevice` and the image goes out as is (`GpuImage::Vulkan`, zero copies); with VA-API
  or D3D11VA it tries to map to Vulkan with `av_hwframe_map` (also no copy) and, if FFmpeg cannot,
  downloads to CPU. NVDEC (CUDA) cannot be mapped to Vulkan in FFmpeg 8.1: downloaded to CPU.
- `DecodeOutput::Gpu` without device (no window): the GPU image stays where the decoder left it
  (`GpuImage::Opaque`, an `AVFrame` kept alive), no copy.

With GPU output, `Decoder::decode` returns the image as soon as FFmpeg delivers it: the GPU may
still be writing it, and the presenter waits on the GPU for the image's semaphore before sampling
(`coroom-render`). The session's "decoded" mark therefore measures decoder delivery, not the end of
GPU work. The decoding thread never blocks waiting for the GPU; it only checks, without waiting,
that the previous frame's image finished within `GPU_WAIT_NS` (otherwise the device was lost or
hung and the frame counts as a decode error).

Constants and options:

- `EXTRA_HW_FRAMES = 6`: extra frames in the GPU decoder pool when the image leaves without a copy
  (those queued towards presentation, the one being presented and those the GPU still samples).
  Set on `extra_hw_frames` only with GPU output.
- `GPU_WAIT_NS = 100 ms`: maximum time the GPU may take to finish a zero-copy image; checked
  without waiting at the next frame.
- Low latency options: `flags=low_delay`; no frame threads (each adds a frame of delay), only
  `thread_type=slice`; dav1d (software AV1) instead uses `max_frame_delay=1`.

Submodules (private): `buffer` (packet and borrowed-buffer helpers), `decode` (the `Decoder` impl),
`download` (CPU output), `gpu` (GPU output and GPU completion tracking), `map` (VA-API/D3D11 →
Vulkan mapping).

| item | description |
|---|---|
| `FfmpegDecoder::new(codec, backend)` | opens the decoder (creating the GPU device when needed) with CPU output |
| `FfmpegDecoder::with_output(codec, backend, output)` | same with the requested output. Errors `DecoderUnavailable` for MediaCodec, a decoder missing from the build, a decoder without `HW_DEVICE_CTX` config for the device, or a device that cannot be created. With the Vulkan backend and the presenter's device (`DecodeOutput::Gpu { vulkan: Some }`), FFmpeg decodes on that device (`device_from_shared`; on failure falls back to its own device). Open failure: `Unsupported("could not open <name>: …")` |
| `output_counts()` | `(frames that came out of the GPU with real hwaccel, software frames)` (FFmpeg silently falls back to software if hwaccel fails) |
| `gpu_frames()` | frames delivered without a CPU copy (GPU image) |
| `shares_presenter_device()` | whether it decodes on the presenter's Vulkan device |
| `Decoder::decode(slices)` | concatenates the frame's slices into one packet (pts = dts = frame id). At most two attempts: if the decoder is full (`EAGAIN`) its frames are drained and the packet sent again; losing it would break references. Still full after draining, or `AVERROR_INVALIDDATA`: `CodecError::MissingReference` (the session asks for an intra). Returns the latest frame received (id from its pts). Errors: `FFmpeg, sending the packet: …`, `FFmpeg, receiving the frame: …` |
| `Decoder::reset()` | flushes and reopens the context (keeps the old one if reopening fails) |
| `Decoder::cpu_copies()` | CPU copies of the last frame: 0 on GPU, 1 for download or software copy, 2 when 10-bit planar is converted to P010 |

GPU output (`gpu`): a frame counts as on GPU when its format is the device's hw format. With the
presenter device: decoded there or mapped there (`map`), wrapped as `GpuImage::Vulkan` with the
visible size, allocated extent and `VkFormat`; if it cannot, downloaded to CPU. Without a device:
`GpuImage::Opaque` named by the pixel format name.

GPU completion tracking (`track_gpu`): per device a `SemaphoreWaiter` (without
`vkWaitSemaphores` nothing is checked). For the pending image of the previous frame, a zero-time
wait; if not done and older than `GPU_WAIT_NS` → `Backend("the GPU did not finish decoding with
<backend> within 100 ms")`. If not done but within time, it is checked again next frame; the newest
image takes over (same queue: when it finishes, the previous one finished), and the deadline is
counted from when **this** image is waited on, so a burst does not accumulate earlier waits onto a
healthy frame.

Mapping (`map`): only `VAAPI`, `D3D11` and `DRM_PRIME` frames with a frames context.
`av_hwframe_ctx_create_derived` to Vulkan (cached per source frames context) +
`av_hwframe_map` with `MAP_READ_DIRECT`. The first failure disables mapping for the decoder and logs
`the <backend> output could not be mapped to the presenter's Vulkan device: it is downloaded to the
CPU`.

CPU output (`download`): width/height must fit `u32` (`image size out of range`). Color: SMPTE 2084
transfer → `ColorSpace::HDR10`, else SDR. Supported software formats (`sw_format` of the hw
frames context for GPU frames): YUV420P/YUVJ420P → I420, NV12, YUV444P/YUVJ444P → I444, P010LE →
P010, YUV420P10LE (dav1d, `hevc`) → converted to P010, the 10-bit format of `render` (one more
copy, `convert::planar10_to_p010`; the downloaded buffer goes back to the pool). Others:
`Unsupported("the decoder delivered an unsupported pixel format (<n>)")`. Size must equal the
format's length (`the decoder delivered incomplete planes`). Output carries the pool
(`with_pool`) except the converted P010. Errors: `FFmpeg, image size: …`, `FFmpeg, GPU download:
…`, `FFmpeg, copying the image: …`, `empty 10-bit plane`, `negative row stride`.

`buffer`: `hw_sw_format(frame)` reads the CPU format of a GPU frame's hw frames context (the one
`av_hwframe_transfer_data` delivers; error `GPU image without a frames context`).
`frame_over(frame, buffer)` points the planes of `frame` (format and size already set) at `buffer`,
packed (align 1) like `av_image_fill_arrays`, with an `AVBufferRef` that frees nothing, so
`av_hwframe_transfer_data` writes straight into the buffer; `frame` must be dropped before
`buffer` moves or changes owner (errors `image too large`, `out of memory for the image`, `the
image does not fit in the output buffer`). `packet_from(slices, pts)` copies the slices into a new
packet (`frame too large`, `out of memory for the packet`).

Tests (`tests/ffmpeg_decoder.rs`): every software decoder opens; a software decoder asked for GPU
output keeps the image on the CPU (not shared, no GPU frames); garbage input does not panic and
`reset` + empty input returns `Ok(None)`.

# coroom-codec: ffmpeg::encoder, ffmpeg::filter, ffmpeg::hw

## ffmpeg::encoder (continued)

### `RateControl`

What the FFmpeg context reports about its rate control **after** opening: `bit_rate`,
`rc_max_rate`, `rc_buffer_size` as they ended up (what the encoder really uses), and the private
rate-mode option asked for (`rc_mode`, `rc`…) if the encoder recognised it. A zero `bit_rate` with
Vulkan Video is FFmpeg's "No rate control settings specified, using fixed QP = 18": fixed QP,
ignoring the bitrate.
Fields: `bit_rate` (bit/s, 0 = no rate control), `max_rate` (bit/s), `buffer_bits` (VBV bits),
`mode` (`Option<String>`).
`Display`: `no rate control (fixed QP): the bitrate did not reach the encoder` when `bit_rate <= 0`;
otherwise `<MODE uppercased>|rate ` + `N kbit/s`, ` (max. N kbit/s)` if `max_rate` differs,
`, VBV N kbit` if a buffer is set. Example: `rate 1000 kbit/s, VBV 33 kbit`.
`read_rate_control(ctx, options, unused)` (private) reads it from an open context; `unused` are the
options `avcodec_open2` returned.

### `FfmpegEncoder`

Low-latency FFmpeg video encoder. State: codec, backend, codec ref, optional GPU device, open
`Session` (context, own hw frames pool, CPU `AVFrame`, its format and size, HDR flag, identity of
the imported hw frames context, `RateControl`, lazily created CPU `Scaler`, HDR-from-RGB
conversion buffer at capture size), configured cap, pending keyframe, next pts, in-flight
`(pts, frame_id, GpuImage)` queue (the capture GPU image and the PipeWire buffer it holds are
released when the packet comes out: by then the GPU has read it), unused options, reopen count,
orphan packet count, last GPU frame that holds nothing of the capture (the D3D11 copy in the own
pool) for `repeat_last`, importer, rate mode, capped-refused flag, ceiling window/trim/fit
count/requested kbps/pending trim/settle counter, zero-copy-failed flag, GPU note, CPU copies of the
last frame.

- `new(codec, backend)`: finds the FFmpeg encoder and creates the GPU device if needed;
  `CodecError::BackendUnavailable` if the build lacks it or there is no device. `configure` must
  be called before encoding.
- `set_rate_mode(mode)`: rate mode from the next open (constant if the backend has no Capped);
  resets refusal and ceiling state.
- `gpu_note()`: why GPU images do not go zero-copy, if so (for `doctor` and logs).
- `zero_copy()`: whether the last GPU frame went in without CPU copies.
- `unused_options()`: options the encoder did not recognise at open (should be none).
- `reopened()`: reopens after `configure` (bitrate or size).
- `orphan_packets()`: packets dropped for matching no pending frame (after each, the next frame is
  intra).
- `rate_control_info()`: `RateControl` of the open encoder.
- `requested_kbps()`: requested target (the ceiling) without the trim.
- `ceiling_trim()`: fraction of the requested target passed to the encoder (1 if it respects the
  ceiling).
- `Drop`: flushes the encoder (send `None`, receive up to 64 packets) before closing; SVT-AV1
  complains when closed without end of stream.

Opening: with Capped, if the controller does not open in that mode, logs
`<encoder> does not open with a ceiling (<err>); staying at a constant rate` and reopens at
constant rate, never trying again. Imported hw frames → encoder takes their format and context;
NVENC/Vulkan/VA-API with a device → own hw frames pool (VA-API initial pool 8); other device →
`hw_device_ctx`; else CPU format. VA-API Capped overrides `global_quality` with
`qvbr_quality(trim)`. Open failure → `Unsupported("<encoder> does not open W×H at F fps: <err>")`.
Opening without a bitrate (except QSV Capped, which runs ICQ without bitrate) logs
`<encoder> opened without a bitrate (<rate control>); unrecognised options: [...]`. The CPU frame
is colour-tagged like the VUI (libswscale takes matrix and range from it). Reopening keeps the open
size and input mode (CPU or imported hw frames); the configured cap never changes.

`Encoder` implementation:
- `configure`: errors `this encoder is for X, not Y`, `the codec needs an even, non-zero size, not
  W×H`, `fps and bitrate must be greater than zero`; opens and resets ceiling state.
- `set_bitrate`: zero → `the bitrate must be greater than zero`; stores the requested target and
  applies it times the trim. Live where `supports_live_bitrate` (sets `bit_rate`, `rc_max_rate` and
  a one-frame `rc_buffer_size`, read by the encoder at its next `avcodec_send_frame`); otherwise
  reopens and the next frame is intra. Not configured → `the encoder is not configured`.
- `repeat_last`: resubmits the last D3D11 own-pool frame as intra with a new pts.
- `encode` / `encode_into`: apply a pending trim, submit, collect output, feed the ceiling watch.
- `gpu_input`: none if zero-copy is disabled, else what the import supports for this backend.
- `rate_control`: `RateControl` as text. `cpu_copies`, `output_size` (after the first frame),
  `cpu_scale` (only if the last frame went through the CPU reduction: the scaler forgets it on every
  frame that does not need it).

Submission:
- Odd or zero width → `the codec needs an even size, not W×H`. The frame is reopened at
  `fit(frame, cap)`.
- GPU images only in 4:2:0 SDR: `capture GPU images are 4:2:0 SDR only, not <format> (the session
  requests CPU-memory capture for 4:4:4 and HDR)`.
- HDR capture (RGBA16F) with an SDR stream: tone map to BGRA before converting.
- CPU path: reopen if the session is imported or another size; fill the CPU frame (converted,
  reduced if larger), upload to the GPU pool if any (`GPU frame`, `upload to the GPU`), send
  (`send the frame`); `EAGAIN` on send counts as sent. Returns image passes + upload as CPU copies.
- Zero-copy path: rebuild the importer when it no longer matches image/size/output (output = the
  capture reduced to the cap). Reopen on the importer's hw frames when they change; if the encoder
  refuses them, note `<backend> does not open with the imported images (<err>); downloading them to
  the CPU`, mark zero-copy failed, rebuild the importer in download mode and use a CPU session.
  Import errors → `GpuImport("could not import the <kind> image into <backend>: <err>")`; no
  download importer either → `GpuImport("<backend> cannot read <kind> capture images: <err>")`
  (the session then moves capture to CPU memory). A D3D11 texture was copied to the own pool (8):
  keeping it holds nothing of the capture, so it is kept for `repeat_last`; a mapped DMA-BUF would
  hold the PipeWire buffer, so it is not. A DMA-BUF is held in the in-flight queue until its
  packet (FFmpeg's mapping does not hold it); a D3D11 texture is already copied. Nothing submitted
  (importer produced no image) → no output.

Output collection: each packet is matched to in-flight frames by pts (all frames with pts ≤ the
packet's are popped); packets of one frame are concatenated; keyframe if any packet is. Waits for
the submitted pts up to `max(3 periods, 50 ms)`, spinning then sleeping per `OUTPUT_SPIN`/
`OUTPUT_POLL`. A packet matching no pending frame (unexpected pts) is lost, and with it the
references of what follows: it is counted, the next frame is forced intra and
`<backend> delivered N packet(s) with no pending frame; dropping them and requesting an intra frame`
is logged. `encode` splits the result into real slices (NAL or OBU) in order; slice count and index
saturate at 255.

Ceiling watch (Capped only): budget = requested kbps / 8 / fps bytes per interval (the link
ceiling). With `per_frame_ceiling`, a non-intra frame over `CEILING_TOLERANCE` × budget once
settled trims in proportion to the excess (at least 10 %, min `MIN_CEILING_TRIM`) in the same
frame and waits `PER_FRAME_SETTLE` + 1 frames. Every second, `next_trim`; with per-frame control
only the recovery from the second applies (trims were already done per frame). A lower trim logs
`<encoder> exceeds the R kbit/s ceiling (X kbit/s, largest frame N KB); asking for T`. The trimmed
target is applied before the next frame.

CPU frame filling: same size → own colour conversion; larger (capture above the cap) → libswscale
reduces and converts in one pass, except HDR from RGB, where the own conversion runs first at
capture size (libswscale cannot produce BT.2020 PQ 10-bit from RGB) and the 10-bit → 10-bit
reduction after (2 passes). Smaller than the session → `the W×H frame is smaller than the W×H
session`. Errors: `writable frame`, `HDR conversion buffer`, `no HDR conversion buffer`,
`no encoder session`, `no importer`.
Conversion (`convert_into`) to the session format, same size: `yuv420p` ← BGRA, I420, NV12;
`nv12` ← BGRA, I420, NV12; `yuv444p` ← BGRA, I444; `nv24` ← BGRA, NV24; `p010le` ← BGRA/RGBA16F
(HDR10), P010; `yuv420p10le` ← BGRA/RGBA16F, P010 (to three planes, 10 bits in the low part).
Errors: `the encoder does not convert <fmt> to <pix_fmt>`, `frame buffer shorter than its size`,
`the frame does not have two|three planes`, `incomplete input plane`, GPU frames →
`a GPU image cannot be copied through the CPU path`.

## ffmpeg::filter

FFmpeg filter graph for GPU frames: `buffer` with a hw frames context → a chain (`scale_vulkan`,
`scale_vaapi`, `hwmap`…) → `buffersink`. `rsmpeg` wraps `AVFilterGraph` but not
`av_buffersrc_parameters_set`, the only way to give `buffer` the input's hw frames context, so the
graph is built with the C API directly.

- `HwFilter` (`pub(crate)`): graph, source and sink filter contexts, chain text (shown by `Debug`).
  `Send`.
- `exists(name) -> bool`: whether this FFmpeg build has filter `name` (GPU filters depend on how
  FFmpeg was built).
- `HwFilter::new(frames, format, (width, height), chain)`: builds the graph for GPU frames of
  `format`, `width × height` from hw frames context `frames`, with chain `chain` (`-vf` syntax).
  Source parameters: time base 1/1000, hw frames context, and full-range RGB with the BT.709 target
  matrix, the same the frames carry (`import::GpuImporter::prepare`): `scale_vulkan` takes the YUV
  conversion coefficients from here. Filter instances are named `input` and `output`; the chain is
  linked `in → chain → out` with `avfilter_graph_parse_ptr`. Once allocated, `Drop` frees the graph
  (and its filters) if anything fails. Errors (String): `invalid filter chain`,
  `out of memory for the filter graph`, `this FFmpeg build has no <name> filter`,
  `could not create the graph input`, `out of memory for the graph parameters`,
  `graph input parameters: <err>`, `graph input: <err>`, `graph output: <err>`,
  `filter chain: <err>`, `graph configuration: <err> (chain "<chain>")`.
- `output_frames()`: hw frames context of the output (`None` if the chain ends in CPU memory).
- `run(frame)`: pushes one frame (the filter takes a new reference; `frame` stays the caller's) with
  `BUFFERSRC_KEEP_PUSH` flags and returns all frames that come out (stops on `EAGAIN`/EOF).

## ffmpeg::hw

Structs from FFmpeg 8.1's `hwcontext_drm.h`, `hwcontext_vulkan.h` and `hwcontext_d3d11va.h`, which
`rusty_ffmpeg` does not generate (their headers depend on Vulkan, libdrm and D3D11 headers).
Declared by hand with `#[repr(C)]`, copying order and types from
`third_party/ffmpeg/include/libavutil/` (libavutil 60, including the deprecated fields it still
compiles: `FF_API_VULKAN_FIXED_QUEUES` and `FF_API_VULKAN_SYNC_QUEUES`). Vulkan types are `ash`'s
(also `#[repr(C)]`, following `vulkan_core.h`); D3D11 COM interfaces are opaque pointers. DRM
structs are only used on Linux (DMA-BUF) and D3D11 ones only on Windows; all are declared on every
system so their layout can be tested.

| Item | C counterpart / fields |
|---|---|
| `AV_NUM_DATA_POINTERS` = 8 | `AV_NUM_DATA_POINTERS` |
| `AV_DRM_MAX_PLANES` = 4 | `AV_DRM_MAX_PLANES` |
| `AVDRMObjectDescriptor` | one DMA-BUF object: PRIME `fd`, total `size`, DRM `format_modifier` (`DRM_FORMAT_MOD_*`) |
| `AVDRMPlaneDescriptor` | one plane of a layer: `object_index`, `offset` in the object, `pitch` (bytes per row) |
| `AVDRMLayerDescriptor` | one layer (an image with its DRM format): `format`, `nb_planes`, `planes` |
| `AVDRMFrameDescriptor` | what `AVFrame.data[0]` points to in `AV_PIX_FMT_DRM_PRIME`: objects and layers with counts |
| `AVVulkanDeviceQueueFamily` | `idx`, `num` queues in use, `flags` (`VkQueueFlagBits`), `video_caps` (`VkVideoCodecOperationFlagBitsKHR`) |
| `QueueLockFn` | `lock_queue`/`unlock_queue` callback (deprecated in libavutil 62) |
| `AVVulkanDeviceContext` | `AVHWDeviceContext.hwctx` of a Vulkan device: allocator, `PFN_vkGetInstanceProcAddr`, instance (Vulkan ≥ 1.3), physical and logical device, enabled features (with `pNext` chain), enabled instance/device extensions and counts, deprecated fixed queue fields (graphics/tx/comp/encode/decode family indices and counts), deprecated queue lock callbacks, `qf` queue families in preference order (64) and `nb_qf` |
| `FrameLockFn` | `lock_frame`/`unlock_frame` callback |
| `AVVulkanFramesContext` | `AVHWFramesContext.hwctx` of a Vulkan frames context: `VkImageTiling`, extra `VkImageUsageFlagBits`, `VkImageCreateInfo` `pNext`, per-plane `VkMemoryAllocateInfo` `pNext`, `AVVkFrameFlags`, `VkImageCreateFlags`, `VkFormat` per image, layers per image, frame lock/unlock |
| `AVVkFrame` | what `AVFrame.data[0]` points to in `AV_PIX_FMT_VULKAN`: images (one if multiplane), tiling, memory, sizes, memory property flags, last accesses, current layouts, timeline semaphores, values from which each image is ready, FFmpeg internal pointer, per-plane offsets, queue family that last used each image |
| `AVD3D11VADeviceContext` | `AVHWDeviceContext.hwctx` of a D3D11VA device: `ID3D11Device*`, `ID3D11DeviceContext*`, `ID3D11VideoDevice*`, `ID3D11VideoContext*`, immediate-context lock/unlock and their argument, pool `D3D11_BIND_FLAG` and `D3D11_RESOURCE_MISC_FLAG` |
| `AVD3D11FrameDescriptor` | `ID3D11Texture2D*` and index in the texture array |
| `AVD3D11VAFramesContext` | `AVHWFramesContext.hwctx` of a D3D11 frames context: own texture array (or null for FFmpeg to create it), bind and misc flags, per-texture descriptors of the pool |

Test `layouts_match_the_c_headers` (64-bit only) compares sizes and offsets with what `gcc` gives
for those headers on x86-64 (Linux and Windows agree: 8-byte pointers, `size_t` and `ptrdiff_t`,
4-byte enums). Key values: `AVDRMFrameDescriptor` 528 bytes, `AVVulkanDeviceContext` 1400,
`AVVulkanFramesContext` 144, `AVVkFrame` 504; `hwcontext_d3d11va.h`: seven pointers and two `UINT`
(64 bytes); three fields and a pointer (24 bytes).

# coroom-codec: ffmpeg, ffmpeg::logging, ffmpeg::names, ffmpeg::device, ffmpeg::error, ffmpeg::vulkan

## ffmpeg

FFmpeg 8 encoders and decoders through `rsmpeg`.

- `FfmpegEncoder`: SVT-AV1 in software and the FFmpeg hardware encoders (Vulkan Video, NVENC, AMF,
  QSV, VA-API) with per-backend low latency options (`encoder::low_latency_options`). The image is
  converted on the CPU (BGRA → I420 or NV12 with the `yuv` crate; if the capture is larger than the
  resolution cap, libswscale downscales and converts in one step, `scale`) and, on backends with
  hw frames, uploaded to the GPU with `av_hwframe_transfer_data`. Zero-copy import lives in
  `import`, where downscaling goes in the same GPU filter as the format conversion.
- `FfmpegDecoder`: dav1d, FFmpeg `h264` and `hevc` in software, and the same `h264`, `hevc` and
  `av1` with `hwaccel` (Vulkan, NVDEC, D3D12VA, D3D11VA, VA-API). GPU output is downloaded to the
  CPU (normally NV12, which `coroom-render` draws without converting) or kept on the GPU.
- Capability probing lives in `probe`, exposed by `crate::Capabilities::probe`.
- Zero copy: `import` brings capture DMA-BUFs and D3D11 textures into encoder hw frames; `vulkan`
  shares the presenter's `VkDevice` with the decoder and synchronizes its images; `filter` builds
  the GPU conversion graphs; `hw` declares the `hwcontext_*.h` structures `rusty_ffmpeg` does not
  generate.
- `rsmpeg` covers almost everything with safe wrappers. `unsafe` in this module is limited to
  reading/writing `AVFrame` planes, `AVPacket` data, GPU device and frames contexts (`hwctx`),
  filter graphs and the Vulkan and D3D11 calls of the zero-copy path. The module is the native
  FFmpeg backend, so it carries `#![allow(unsafe_code)]` (CONTRIBUTING: `unsafe` only in native
  backends).

Layout: `src/ffmpeg.rs` (was `ffmpeg/mod.rs`); child modules keep their names and visibility
(`pub decoder`, `pub encoder`, `pub(crate) filter`, `pub fingerprint`, `pub(crate) hw`,
`pub(crate) import`, `pub(crate) probe`, `pub probe_child`, `pub(crate) scale`, `pub(crate)
vulkan`). New private submodules `device`, `error`, `logging`, `names` are re-exported at
`ffmpeg::` so every path stays the same.

| item | description |
|---|---|
| `version() -> String` | FFmpeg version actually running (the loaded `libavutil`, e.g. `8.1.2`) |
| `library_dir() -> String` | FFmpeg library directory: on Linux, that of the `libavcodec` really loaded (found in `/proc/self/maps`; in the Flatpak, the `codecs-extra` extension when present); otherwise the build one (`COROOM_FFMPEG_LIB_DIR`, from `FFMPEG_LIBS_DIR`) |
| `HW_CONFIG_DEVICE_CTX` | `AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX` as `i32` |
| `MAP_READ` (unix) | `AV_HWFRAME_MAP_READ` (DMA-BUF import only) |
| `MAP_READ_DIRECT` | `AV_HWFRAME_MAP_READ \| AV_HWFRAME_MAP_DIRECT` |
| `BUFFERSRC_KEEP_PUSH` | `AV_BUFFERSRC_FLAG_KEEP_REF \| AV_BUFFERSRC_FLAG_PUSH` |

The C enum constants are cast to `i32`: `bindgen` emits them as `u32` on Linux and `i32` on Windows
(there the cast is redundant and clippy flags it, hence `#[allow(clippy::unnecessary_cast)]`).

Tests (`ffmpeg/tests.rs`): FFmpeg ≥ 8 and a non-empty library dir; every codec/backend has an
encoder name except software HEVC/H.264, every decoder combination has a name; creating a missing
CUDA device fails with `could not create the cuda device…` without panicking.

## ffmpeg::logging

| item | description |
|---|---|
| `default_log_level()` | FFmpeg log level of this process from `COROOM_FFMPEG_LOG` (`quiet`, `error`, `warning`, `info`, `verbose`, `debug`), default `fatal`. FFmpeg writes to stderr; errors that matter already come back as `CodecError` with the `av_strerror` text, and expected ones (CUDA without NVIDIA, VA-API without `/dev/dri`…) must not clutter the console |
| `log_warning(message)` | warning through the FFmpeg log (`coroom: <message>`, visible with `COROOM_FFMPEG_LOG=warning` or higher), e.g. why the zero-copy path is not used; NUL bytes become spaces |
| `init_logging()` | applies `default_log_level` once per process |
| `set_log_level(level)` | `av_log_set_level` |

## ffmpeg::names

| item | description |
|---|---|
| `encoder_name(codec, backend)` | FFmpeg encoder name: `{av1,hevc,h264}_{vulkan,nvenc,amf,qsv,vaapi}`, `libsvtav1` for software AV1; `None` for software HEVC (no LGPL software encoder) and software H.264 (that is OpenH264, outside FFmpeg) |
| `decoder_name(codec, backend)` | `libdav1d` for software AV1, `av1` with hardware; `hevc`, `h264` for any backend (with `hwaccel` when the backend is hardware) |
| `encoder_device(backend)` | Vulkan, CUDA (NVENC), QSV, VA-API; `None` for AMF (opens its own device: D3D11 on Windows, Vulkan on Linux, NV12 input) and software |
| `decoder_device(backend)` | Vulkan, CUDA (NVDEC), D3D12VA, D3D11VA, VA-API; `None` for software and MediaCodec (not FFmpeg; `FfmpegDecoder` rejects it earlier) |
| `hw_pixel_format(device)` | GPU pixel format of each device type (`VULKAN`, `CUDA`, `QSV`, `VAAPI`, `D3D11`, `D3D12`; otherwise `NONE`) |

## ffmpeg::device

| item | description |
|---|---|
| `create_device(type)` | creates the FFmpeg `AVHWDeviceContext` of that type on the default adapter; for VA-API runs `libva_check` first. Error: `could not create the <type> device: <ffmpeg error>` |
| `LIBVA_MIN_VERSION = "2.21"` (pub) | minimum libva this FFmpeg links: 2.21 has `vaMapBuffer2`, which FFmpeg 8.1 calls through its implib; with an older libva the call does not resolve and the process **aborts** (SIGABRT when opening any VA-API encoder/decoder) instead of failing |
| `libva_check()` (pub) | Linux: without opening a device, `dlopen("libva.so.2")` and looks up `vaMapBuffer2`; result cached per process. Errors: `libva.so.2 not found (libva ≥ 2.21 is required)`, `the system libva is older than 2.21 (no vaMapBuffer2): FFmpeg 8.1 would abort when opening VA-API; update libva or use Vulkan Video`. Called before creating a VA-API device (probe and session) and shown by `coroom doctor`. Other systems: always `Ok` |

## ffmpeg::error

| item | description |
|---|---|
| `describe(err)` | `rsmpeg` error text plus FFmpeg's message (`av_strerror`) for AV/send/receive codes |
| `describe_code(code)` | `<av_strerror text> (<code>)` or `error <code>` |
| `backend_error(what, err)` | `CodecError::Backend("FFmpeg, <what>: <describe>")` |
| `open_codec(ctx, options)` | opens `ctx` with `options` (keys/values with NUL are skipped) and returns the option names the codec did not recognize. Does not use `rsmpeg` 0.18 `AVCodecContext::open`: if `avcodec_open2` fails after replacing the dictionary, `rsmpeg` frees the old one again (double free, seen probing `av1_vulkan` with lavapipe). Here the dictionary is always the one `avcodec_open2` leaves |

## ffmpeg::vulkan

FFmpeg Vulkan on the zero-copy path. Submodules (private, re-exported): `device`, `frame`,
`query`, `semaphore`.

| item | description |
|---|---|
| `device_from_shared(shared)` | FFmpeg Vulkan `AVHWDeviceContext` over the `VkDevice` created by `coroom-render` (`wgpu`) with video queues and extensions, so decoded images can be sampled by the presenter without copies. FFmpeg does not destroy a device it did not create (no device `free` is set, only ours, which drops the strings and structs the context points at: `SharedKeep`). Requires `vkGetInstanceProcAddr` and device, timeline semaphores and synchronization2, 1–64 queue families. Enables 1.3 `synchronization2`, 1.2 `timeline_semaphore`, 1.1 `sampler_ycbcr_conversion` as reported. Deprecated fixed queue-family fields are set to -1/0: `qf` rules. Errors: `the shared Vulkan device is incomplete`, `… lacks timeline semaphores and synchronization2, which FFmpeg needs`, `… has no queues for FFmpeg`, `FFmpeg rejected the presenter's Vulkan device: …` |
| `handles(device)` | `(VkInstance, VkDevice)` raw handles; `(0, 0)` if not Vulkan |
| `adapter_identity()` | creates an FFmpeg Vulkan device and returns `<device name> / driver <version> / vulkan <major.minor.patch>` (GPU identity for the calibration cache); name fallback `vendor 0x.. device 0x..`; driver version decoded per vendor (NVIDIA 0x10DE: 10.8.8.6 bits; others: Vulkan encoding) |
| `drm_modifiers(device)` | DRM modifiers the Vulkan device can import and sample for `VK_FORMAT_B8G8R8A8_UNORM` (capture `XRGB8888`), offered by the capture to PipeWire: single-plane with `SAMPLED_IMAGE`, in driver order with linear last (the others are the compositor's native ones). Empty without `VK_EXT_image_drm_format_modifier` and `VK_EXT_external_memory_dma_buf` enabled. Used on Linux only |
| `VkFrameAccess::new(frame)` | wraps a decoded Vulkan `AVFrame` if it is NV12 in a single multiplane image (`G8_B8R8_2PLANE_420_UNORM`, `UNDEFINED` treated as such) — what the presenter imports; returns it with `VkImageInfo { format, extent }` (allocated size, may exceed the visible one) |
| `VulkanFrameAccess for VkFrameAccess` | `hwcontext_vulkan.h` sync protocol (`lock_frame`, timeline semaphore, layout) the presenter follows when importing: `lock` takes FFmpeg's frame lock once and reads image, layout, access, semaphore, value, queue family of image 0; `unlock(update)` writes the layout, access, family and semaphore value our commands will signal, then unlocks. Dropping unlocks a forgotten lock |
| `SemaphoreWaiter` | CPU wait on an FFmpeg image's timeline semaphore (`vkWaitSemaphores`, loaded through `vkGetDeviceProcAddr`; Vulkan 1.2, mandatory in FFmpeg); `None` if not Vulkan or missing. `wait(sem, value, timeout_ns)` returns whether it reached it (semaphore 0 → true) |
| `buffer_key(buffer)` | opaque pointer of an `AVBufferRef`'s data (to compare contexts); 0 for null |

# coroom-codec: color, gpu, pool, slices

## color

Color space and video format. Video travels in **BT.709 limited range** (what every decoder and
display expects for HD content) and, with HDR, in **BT.2020 with PQ** (SMPTE ST 2084, "HDR10") at
10 bits. The format of a stream (`VideoFormat`) joins chroma subsampling (`Chroma`: 4:2:0 or
4:4:4) and color space (`ColorSpace`); it travels in `CodecSelected` and is used by the conversion
(`crate::convert`), the encoders' VUI and the `coroom-render` shader. Also holds the floating-point
transfer functions shared by the CPU conversion and the shader tests: sRGB, PQ (EOTF and inverse),
the BT.709 → BT.2020 primaries matrix and reading half floats (`f16`) of HDR capture.
Submodules `color::transfer` and `color::half` are private; their items are re-exported from
`color`.

- `Matrix`: YCbCr coefficients and primaries. `Bt709` (Kr 0.2126, Kb 0.0722, sRGB primaries),
  `Bt2020` (non-constant luminance, Kr 0.2627, Kb 0.0593, BT.2020 primaries). `coefficients()` →
  `(Kr, Kb)`.
- `Range`: `Limited` ("TV": Y in [16, 235], chroma in [16, 240] at 8 bits), `Full` ([0, 255]).
- `Transfer`: `Sdr` (display curve sRGB / BT.1886; values as they come from capture), `Pq` (SMPTE
  ST 2084, absolute luminance up to 10 000 nits).
- `ColorSpace { matrix, range, transfer }`: `SDR` = BT.709 limited SDR (default); `HDR10` = BT.2020
  PQ limited. `is_hdr()` = transfer is PQ. `Display`: `BT.709 SDR, limited range`,
  `BT.2020 PQ (HDR10), limited range` (`full range` for `Full`).
- `Chroma`: `Yuv420` (default; one chroma pair per 2 × 2 pixels), `Yuv444` (chroma per pixel; sharp
  text; few encoders support it).
- `VideoFormat { chroma, color }`: depth follows the transfer (PQ 10 bits, SDR 8). Constants
  `SDR_420` (default), `SDR_444`, `HDR10_420`. `bit_depth()`, `is_hdr()`, `is_default()` (4:2:0 SDR
  8-bit, the only one that goes zero-copy through the GPU). `Display`: `4:2:0 SDR`, `4:4:4 SDR`,
  `4:2:0 HDR10 10 bits`.

### color::transfer

- `SDR_WHITE_NITS = 203.0`: reference white of SDR inside an HDR stream (BT.2408).
- `SCRGB_NITS = 80.0`: luminance of 1.0 in scRGB (float format of Windows HDR capture and Linux
  compositors).
- `PQ_MAX_NITS = 10 000`.
- `srgb_to_linear` / `linear_to_srgb`: piecewise sRGB curve, [0, 1] ↔ [0, 1], sign preserved
  (extended scRGB). Thresholds 0.04045 / 0.0031308.
- PQ constants m1 = 2610/16384, m2 = 2523/4096·128, c1 = 3424/4096, c2 = 2413/4096·32,
  c3 = 2392/4096·32. `pq_from_nits` = inverse EOTF (nits → signal [0, 1], clamped);
  `pq_to_nits` = EOTF.
- `BT709_TO_BT2020`: linear-light primaries matrix (BT.2087 table 2), row-major;
  `BT2020_TO_BT709` its inverse. `mul3(m, rgb)`: 3 × 3 matrix times vector.
- `TONE_KNEE = 0.9`; `tone_map(rgb)`: HDR to SDR display, linear light relative to SDR white
  (1.0 = `SDR_WHITE_NITS`) → [0, 1]. Identity up to the knee, Reinhard shoulder above, applied to
  max(R, G, B) so hue is kept (the idea of the BT.2390 EETF, simpler): SDR content in an HDR stream
  looks almost the same and only highlights are compressed. Negatives (outside BT.709 gamut) clamp
  to 0. The `coroom-render` shader does the same.

### color::half

- `f16_to_f32(bits)`: IEEE 754 binary16 → f32 (HDR capture delivers `R16G16B16A16Float`);
  subnormals are normalized; Inf/NaN kept.
- `f32_to_f16(value)`: round to nearest (for tests and synthetic patterns); a rounding carry
  bumps the exponent, as it should; overflow → Inf, underflow below 2^-25 → signed zero.

## gpu

GPU images that travel the pipeline without going through CPU memory.

- **Encoder input**: a PipeWire DMA-BUF (`DmaBufImage`, Linux) or a Windows.Graphics.Capture D3D11
  texture (`D3D11Image`, Windows). The FFmpeg encoder wraps them in an `AVFrame` of
  `AV_PIX_FMT_DRM_PRIME` or `AV_PIX_FMT_D3D11` and takes them to its hw frames without a CPU copy
  (see `ffmpeg::import`).
- **Decoder output**: an FFmpeg Vulkan image (`VulkanImage`) created on the same `VkDevice` as the
  presenter (described by `SharedVulkanDevice`), which `coroom-render` imports into `wgpu` without
  copy; or a GPU image that cannot be presented without a copy (`OpaqueImage`: without a window it
  is not needed). On Android (feature `mediacodec`), a MediaCodec output buffer already in the view
  `Surface` that only has to be released to the screen (`crate::mediacodec::SurfaceFrame`).

`GpuInput` says which GPU input an encoder accepts (hence what the capture must ask for) and
`DecodeOutput` where the decoder leaves its images. This module has no `unsafe`: images carry
descriptors (`OwnedFd`, reference-counted COM pointers of the `windows` crate) and Vulkan handles
as integers; the real users are in `ffmpeg`. Private submodules `gpu::capture` (DMA-BUF, D3D11,
`fourcc_name`) and `gpu::vulkan` (Vulkan types) are re-exported from `gpu`.

- `DRM_FORMAT_MOD_LINEAR = 0`; `DRM_FORMAT_MOD_INVALID = 0x00ff_ffff_ffff_ffff` ("implicit"
  modifier: the driver decides the layout).
- `fourcc(b"XR24")`: DRM four-character code (`drm_fourcc.h`, little-endian packing).
  `DRM_FORMAT_XRGB8888` (`XR24`, one 32-bit plane B, G, R, X in memory), `DRM_FORMAT_ARGB8888`
  (`AR24`, B, G, R, A), `DRM_FORMAT_XBGR8888` (`XB24`, R, G, B, X), `DRM_FORMAT_ABGR8888` (`AB24`,
  R, G, B, A). `fourcc_name(code)`: the four letters for messages, non-graphic bytes as `?`.
- `KeepAlive = Arc<dyn Any + Send + Sync>`: something that must stay alive while the image is used
  (PipeWire buffer, WGC frame, FFmpeg `AVFrame`…); released with the last `Arc`.
- `DmaBufPlane { fd: OwnedFd (owned, closed on drop), offset, stride }` (unix).
- `DmaBufImage { planes (one for 32-bit RGB), modifier (explicit or MOD_INVALID), fourcc, width,
  height, keepalive (the PipeWire buffer returns to the producer when dropped) }` (unix). `Debug`
  prints the modifier in hex and the fourcc name.
- `D3D11Image { texture, subresource, device (the capture's), width, height, keepalive (the WGC
  frame, which does not return to its pool while alive) }` (Windows; format
  `DXGI_FORMAT_B8G8R8A8_UNORM`). The `windows` crate COM interfaces are reference-counted and
  `Send + Sync` (D3D11 is free-threaded; the immediate context is protected with
  `ID3D11Multithread`).
- `VulkanFrameState`: `{ image (VkImage), layout (VkImageLayout), access (VkAccessFlags of last
  access), semaphore (timeline VkSemaphore), semaphore_value (ready from this value),
  queue_family (last user) }`: sync state of an FFmpeg `AVVkFrame`, read with the frame locked.
- `VulkanFrameUpdate`: `{ layout, access, semaphore_value (previous + 1, signalled when done),
  queue_family }`: what the user changed.
- `trait VulkanFrameAccess: Send + Sync`: synchronized access following `hwcontext_vulkan.h`:
  lock right before submitting, wait on the semaphore at `semaphore_value`, signal it to
  `semaphore_value + 1`, record the new layout and unlock right after submitting. `lock()`
  (`AVVulkanFramesContext.lock_frame`) returns the state; `unlock(update)` records the update (if
  commands were submitted) and unlocks; without a prior `lock` it does nothing.
- `VulkanImage { width, height (visible), image_width, image_height (allocated; decoders align,
  e.g. 1080 → 1088 rows), format (VkFormat, usually `G8_B8R8_2PLANE_420_UNORM`, NV12), instance,
  device (FFmpeg's = presenter's), access }`.
- `OpaqueImage { kind ("cuda", "vaapi"…), keepalive (the FFmpeg frame) }`: e.g. NVDEC without a
  shared Vulkan device.
- `GpuImage`: `DmaBuf` (unix), `D3D11` (Windows), `Vulkan`, `Opaque` (can only be dropped),
  `MediaCodec` (feature `mediacodec`: output buffer decoded into the view `Surface`; presentation
  releases it with `SurfaceFrame::present`; dropped unpresented (last `Arc`) it returns to the
  decoder undrawn). `kind()`: short name (`DMA-BUF`, `D3D11`, `Vulkan`, opaque kind,
  `MediaCodec`). Equality is identity (same `Arc`), never pixel comparison.
- `GpuInput`: `None` (default, CPU memory only), `DmaBuf { modifiers }` (Linux; DRM modifiers the
  encoder can import for `XRGB8888`, in preference order), `D3D11` (Windows). `is_gpu()`.
- `SharedQueueFamily`: `{ index, count (queues FFmpeg may use), flags (VkQueueFlags), video_caps
  (VkVideoCodecOperationFlagsKHR, 0 if not video) }`.
- `SharedFeatures`: `{ timeline_semaphore (required), synchronization2 (required),
  sampler_ycbcr_conversion }`: features enabled on the shared device that FFmpeg cares about.
- `SharedVulkanDevice { get_instance_proc_addr (address of the loader `wgpu` uses), instance,
  physical_device, device, instance_extensions, device_extensions, queue_families (for FFmpeg,
  preference order), features, keepalive (the `wgpu` device, must outlive FFmpeg) }`: the
  presenter's device FFmpeg decodes on so decoded images can be sampled without copy. Described by
  `coroom-render` (which created it with the video queues and extensions) and consumed by
  `ffmpeg::vulkan`. FFmpeg only gets queue families `wgpu` does not use, except graphics, which
  goes last so images are created in concurrent mode with it.
- `DecodeOutput`: `Cpu` (default; I420 or NV12, with a copy if the decoder is a GPU one) or
  `Gpu { vulkan }`: with `vulkan`, on that device (decoding on it or mapping to it), falling back
  to CPU if impossible; without it (no window) the image stays where the decoder leaves it
  (`GpuImage::Opaque`). `is_gpu()`.
- `zero_copy_forced()`: `COROOM_ZERO_COPY` = `1`/`on`/`yes`/`true` (trimmed, case-insensitive)
  forces zero-copy paths disabled by default because of driver bugs (D3D11 → Vulkan Video on
  Windows).
- `zero_copy_disabled()`: `COROOM_ZERO_COPY` = `0`/`off`/`no`/`false`: the user disabled zero copy
  (capture in shared memory or staging texture, upload to the GPU and download to CPU).

## pool

Image buffers reused between frames (`BufferPool`). Allocating and freeing several megabytes per
frame costs (on Windows each large allocation is a `VirtualAlloc` with its page faults; on Linux
`calloc` zero-fills) and is unnecessary work: the decoder writes the whole image. The pool keeps a
few buffers of the size in use; the decoder takes one (`take`) and the frame consumer returns it
(`give`) once uploaded to the GPU. Buffers that never come back (drops in channels) are harmless:
the pool allocates another.

- `POOL_CAPACITY = 4`: buffers in flight between decoder and presentation (one decoding, up to two
  in the channel, one presenting).
- `BufferPool::new(capacity)` (capacity at least 1), `default()` (`POOL_CAPACITY`), `shared()`
  (`Arc` with default capacity).
- `take(len)`: a buffer of exactly `len` bytes: a stored one whose capacity fits (its content is
  the previous frame's, which the taker overwrites entirely; `resize` only writes the missing
  bytes), otherwise a new zeroed one.
- `give(buffer)`: return for reuse (zero-capacity buffers ignored). When full, the smallest stored
  buffer is freed if smaller than the incoming one; otherwise the incoming one is dropped.
- `free_count()`: buffers stored now. A poisoned mutex is recovered, never propagated.
- Equality is identity (so `RawFrame` stays comparable without looking inside).

## slices

Split of an encoder packet into its real slices. FFmpeg delivers one complete access unit per
`AVPacket` on every backend (it does not expose per-slice output of NVENC or others), so slices
are separated afterwards:

- **H.264 and HEVC** (Annex B): one slice per VCL NAL (H.264 types 1-5 and 20; HEVC 0-31). Non-VCL
  NALs (SPS, PPS, VPS, SEI, AUD…) go with the slice that follows them; trailing ones with the last
  slice. Start codes `00 00 01` and `00 00 00 01`; leading zero bytes before the first start code
  count as padding; a packet that does not begin with a start code is not understood.
- **AV1** (OBUs with size field, as FFmpeg writes them; AV1 §6.2.2 types): one slice per tile-group
  OBU (`OBU_TILE_GROUP` = 4, `OBU_FRAME` = 6, `OBU_TILE_LIST` = 8); sequence header, temporal
  delimiter, frame header (3) and metadata go with the next one. SVT-AV1 and almost all hardware
  encoders write a single `OBU_FRAME` per frame: AV1 tiles (`tile-rows`/`tile-columns`) are not
  independent slices in the stream, so AV1 comes out as one slice unless the encoder emits several
  tile groups. An OBU with the forbidden bit, an overlong size or a LEB128 longer than 8 bytes
  makes the packet not understood.

Concatenating the slices in order gives back the original packet, which is what the decoder
receives.

- `split_slices(codec, data) -> Vec<Range<usize>>`: ranges of `data` with each slice, in order and
  without gaps. Units are grouped: each VCL unit opens a new slice starting at the first non-VCL
  unit immediately before it; everything before the first slice joins it. If the packet is not
  understood (or has no VCL unit), a single range with everything; empty data → no ranges.
- Private tests live in `slices/tests.rs` (they use the private `leb128` and OBU constants).

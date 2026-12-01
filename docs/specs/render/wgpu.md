# coroom-render: wgpu, wgpu::queues, wgpu::plan, wgpu::device, wgpu::adapter, wgpu::context, wgpu::surface, wgpu::import

## wgpu
- Window `wgpu` device (`GpuContext`) and surface. Prefers a hardware adapter with the Vulkan backend and accepts
  any as fallback (`select_adapter`); presents in `Immediate` if supported, else `Mailbox`, else `Fifo`, with one
  frame queued (`GpuContext::surface_setup`). The same device draws the UI (`iced_wgpu`) and the video
  (`layer::VideoLayer`) in the same pass.
- Zero-copy Vulkan images: with the Vulkan backend, if the adapter has a video decode queue family
  (`VK_KHR_video_decode_queue` with H.264, HEVC or AV1), another compute or transfer family distinct from wgpu's,
  and Vulkan 1.3, the device is created through `wgpu-hal` (`open_with_callback`) adding those queues, the video
  extensions (plus external memory and DMA-BUF ones if present) and `synchronization2`, and described in a
  `VulkanDeviceShare` so FFmpeg decodes on it. Each `PresentImage::Vulkan` is imported with `texture_from_raw`
  (without ownership: the image belongs to FFmpeg and lives as long as the `wgpu::Texture`), transitioned to
  `SHADER_READ_ONLY_OPTIMAL` with a barrier submitted waiting on FFmpeg's timeline semaphore at its value; the next
  submission (the one drawing the UI) signals it to the next value, and that value and the layout are recorded in
  the `AVVkFrame` (locked meanwhile, as `hwcontext_vulkan.h` requires): `VideoImporter`. If anything is missing,
  the device is the usual one and the decoder downloads the image to CPU. `COROOM_ZERO_COPY=0` disables it.
- All render `unsafe` lives in this module tree (`#![allow(unsafe_code)]` on `wgpu.rs`, inherited by submodules);
  rationale: interop with `wgpu-hal` and raw Vulkan (native render backend).
- `create_instance(display)`: wgpu instance with the primary backends (Vulkan, DX12, Metal), overridable with
  `WGPU_BACKEND`; `display` is the compositor connection (winit's `OwnedDisplayHandle`).
- `adapter_rank`: hardware before CPU, Vulkan before others, discrete before integrated (then virtual, other, CPU).
- `select_adapter(instance, surface)`: best-ranked adapter compatible with `surface`; else `request_adapter`
  high-performance; error `Unsupported("no graphics adapter: …")`.
- `optional_features(adapter)`: `TEXTURE_FORMAT_16BIT_NORM` if available (R16Unorm/Rg16Unorm for 10-bit video).
- `request_device(adapter)`: device with default limits (at adapter resolution); error `Backend("could not open the
  device: …")`.

## wgpu::queues
- `QueueFamilyInfo { index, flags, count, video_caps }`: queue family of a physical device.
- `plan_queue_families(families, graphics) -> Option<Vec<SharedQueueFamily>>`: families handed to the decoder as
  `(decode, compute, transfer)`, never wgpu's graphics family, each with count 1, then graphics last (only so that
  FFmpeg creates images shared with it). `None` if no decode family with codecs, or no compute family other than
  wgpu's, or transfer is not covered (by a transfer family, the compute one or the decode one): otherwise FFmpeg
  would submit to wgpu's queue from another thread.
- `queue_families(instance, physical_device)` (unsafe): families with their video capabilities. Safety contract:
  `instance` and `physical_device` valid, Vulkan instance ≥ 1.1.

## wgpu::plan
- `VIDEO_MAINTENANCE`: Vulkan Video maintenance extensions (`ash` 0.38 only ships the first; the second is named by
  C string). `EXTERNAL_MEMORY`: external memory/semaphore extensions for mapping VA-API → Vulkan via DMA-BUF
  (Linux), enabled when present.
- `VideoPlan`: features, limits, extensions, families, codec labels and unused video extensions (offered by the
  driver, not enabled here: FFmpeg enables them on its own device and, without them, decodes AV1 another way).
- `video_plan(adapter) -> Result<VideoPlan, String>`: whether the adapter can share its device with the decoder and
  what to request; else why: disabled with `COROOM_ZERO_COPY=0`/`off`/`no`/`false`; not Vulkan; cannot sample
  NV12; lacks Vulkan 1.3 with synchronization2; no `VK_KHR_video_decode_queue`; no H.264/HEVC/AV1 decode; no
  separate decode and compute family. wgpu-hal always uses family 0 (checked again once the device is open).
- `probe_zero_copy()`: for `coroom doctor`, whether the presenter could import decoder images without copy on the
  adapter it would pick, and why not.
- `unused_label(names)`: joined names, or "none".

## wgpu::device
- `VulkanImporter { device, graphics_family }`: what is needed to import decoder images on this device.
- `open_video_device(adapter)`: opens the adapter's device with what FFmpeg needs to decode on it; `None` if the
  adapter does not allow it (the usual device is opened instead) or wgpu's queue family is not 0.

## wgpu::adapter
- `AdapterSummary { name, backend, device_type, driver }`: readable adapter description; `from_info` maps device
  type to "dedicated GPU" / "integrated GPU" / "virtual GPU" / "CPU (software)" / "other" and joins driver and
  driver info. Display: `name (backend, type[, driver])`.
- `probe_adapter()`: adapter the presenter would pick, without a window; for `coroom doctor`.

## wgpu::context
- `GpuContext { adapter, device, queue, .. }`: the window's wgpu device shared by the UI (`iced_wgpu`) and the video
  (`layer::VideoLayer`): one `wgpu::Device` for everything. With Vulkan and video queues it is opened so the
  decoder decodes on it (`vulkan_share`) and images are imported without copy (`importer`); otherwise the usual
  device and video arrives in CPU memory.
  - `new(instance, surface)`: opens the best adapter compatible with `surface` (or none, for offscreen drawing).
  - `adapter_summary()`, `vulkan_share()`, `importer()`.

## wgpu::surface
- `GpuContext::surface_setup(surface, w, h)`: non-sRGB format (UI and video write gamma-space values), the
  lowest-latency mode and one frame queued (`desired_maximum_frame_latency = 1`); alpha = first supported or Auto;
  sRGB view format added when the surface format has an sRGB suffix. Error `Unsupported("the surface offers no
  format")`.
- `GpuContext::hdr_available(surface)`: surface supports `hdr::HDR_FORMAT` (`Rgba16Float`) with
  `ExtendedSrgbLinear`.
- `GpuContext::surface_setup_with(.., hdr)`: like `surface_setup` and, with `hdr` and support, HDR: `Rgba16Float`
  surface with `ExtendedSrgbLinear` and the UI drawn into `hdr::HdrOutput`'s intermediate texture
  (`SurfaceSetup::hdr`).
- `HdrSurface { sdr_white_scale, headroom }`: final-pass scale to SDR white (`hdr::sdr_white_scale`) and display
  headroom (`hdr::headroom`).
- `SurfaceSetup { config, render_format, mode, hdr }`: `config` for `surface.configure`; render view format (no
  sRGB; in HDR the intermediate texture's); present mode; HDR data when on an HDR surface.
- `choose_present_mode(available)`: Immediate > Mailbox > Fifo.
- `Acquired`: `Frame(texture)` or `Skip` (not now: window hidden, busy or outdated after reconfiguring; retry later).
- `configure_surface(surface, device, config)`: configures inside a validation error scope; if the adapter can no
  longer present on it (the desktop closed the connection, e.g. it failed to import its images) returns
  `RenderError::SurfaceRejected` instead of wgpu's panic on the validation error.
- `acquire(surface, device, config)`: up to two tries; reconfigures on Suboptimal/Outdated; Timeout/Occluded →
  Skip; Lost → `SurfaceLost`; Validation → `Backend("validation error while acquiring the surface image")`.

## wgpu::import
- `VideoImporter` (Clone, shared by window and video): importer of decoder Vulkan images on a `GpuContext` device.
- `import(device, queue, video, frame)` (crate): checks the frame is NV12 (`G8_B8R8_2PLANE_420_UNORM`) on this
  device (else `Unsupported("the decoded image is not NV12 on the window device")`); locks the image, wraps it in a
  `wgpu::Texture` (`texture_from_raw`), records and submits the barrier to `SHADER_READ_ONLY_OPTIMAL` waiting on
  FFmpeg's semaphore, leaves the next-value signal for the **next queue submission** (the one drawing the UI with
  the video), and unlocks recording that value and the layout (or unlocks with no update on error).
- Errors: missing image handle or semaphore; device/queue not Vulkan; barrier could not be recorded.
- The `wgpu::Texture` keeps the image (and the `AVFrame`) alive until the GPU finishes (keepalive Arc dropped in the
  texture's drop callback).
- Barrier uses `QUEUE_FAMILY_IGNORED`: images are concurrent between FFmpeg's families and wgpu's, no ownership
  transfer.

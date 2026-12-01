# coroom-render: frame, planar, vulkan, presenter

## frame
- `CursorOverlay { x, y, visible }`: locally drawn cursor position in remote-frame pixels and visibility.
- `CursorImage { id, width, height, hotspot_x, hotspot_y, rgba }`: cursor shape, 8-bit non-premultiplied RGBA
  (`width × height × 4` bytes R, G, B, A); `id` identifies the shape (unchanged id = not re-uploaded); size in
  remote-frame pixels; hotspot = pixel that falls on the cursor position.
  - `is_valid()`: width and height in 1..=512 and `rgba.len() == width × height × 4`.
- `PresentImage`: image of a decoded frame (colour space lives in `PresentFrame::color`).
  - `Planar(PlanarImage)`: CPU image in one buffer with planes at offsets (I420, NV12, I444, P010); the pipeline
    path, no CPU copies.
  - `I420 { y, u, v, y_stride, uv_stride }`: 8-bit 4:2:0, three planes; Y `height` rows of `y_stride` bytes; U, V
    `ceil(height/2)` rows of `uv_stride` bytes.
  - `Nv12 { y, uv, y_stride, uv_stride }`: 8-bit 4:2:0 semiplanar; UV interleaved U,V,..., `ceil(height/2)` rows,
    `uv_stride ≥ 2 × ceil(width/2)`.
  - `I444 { y, u, v, y_stride, uv_stride }`: 8-bit 4:4:4, three full-size planes (`height` rows each).
  - `P010 { y, uv, y_stride, uv_stride }`: 10-bit 4:2:0 semiplanar (HDR), 16-bit little-endian words with the 10
    bits in the high part; `y_stride ≥ 2 × width`, `uv_stride ≥ 4 × ceil(width/2)`.
  - `Vulkan(VulkanFrame)`: decoder NV12 Vulkan image on the presenter's device, imported without copy.
  - `Gpu`: GPU image this presenter cannot show without copying (only `NullPresenter` accepts it: without a window
    there is no need to show it).
- `PresentFrame { frame_id, width, height, image, color }`: decoded frame ready to present; `frame_id` is used for
  the presentation timestamp.

## planar
- `PlanarLayout`: `I420` (8-bit 4:2:0, three planes), `Nv12` (8-bit 4:2:0 semiplanar), `I444` (8-bit 4:4:4, three
  full-size planes), `P010` (10-bit 4:2:0 semiplanar in 16-bit words, HDR).
  - `planes()`: 3 for planar, 2 for semiplanar. `semiplanar()`: chroma interleaved in one two-channel plane (Nv12,
    P010).
  - `plane_extents(w, h)`: useful bytes per row and rows of each plane; third is `(0, 0)` for semiplanar.
- `PlaneRegion { offset, stride }`: where a plane starts in a `PlanarImage` buffer (bytes) and bytes per row.
- `Recycle` trait: who receives a `PlaneBuffer`'s bytes back on drop (the decoder pool, in another crate);
  `recycle(buffer)` takes it for reuse.
- `PlaneBuffer`: pixel buffer that returns to its lender on drop (if lent). `new(data)`: owned, freed on drop;
  `recycled(data, recycle)`: lent, handed back on drop. Derefs to `[u8]`. `Clone` produces an owned copy (does not
  return to the original's pool). Equality compares bytes.
- `PlanarImage { layout, data, planes }`: CPU image in one buffer with planes at offset and stride, as a decoder
  delivers it, without splitting into copies; third plane unused for semiplanar.
  - `compact(layout, w, h, y_stride, data)`: compact layout as decoders deliver: luma rows of `y_stride` bytes, then
    chroma planes with exact rows (`ceil(w/2)` bytes, doubled when interleaved or 16-bit; `w` for 4:4:4).
  - `plane(i)`: bytes of plane `i` from its offset to end of buffer; empty if the offset is out of range.

## vulkan
- `ExternalImageState { image, layout, access, semaphore, semaphore_value, queue_family }`: sync state of an
  external Vulkan image, read while locked (`VkImage`, current `VkImageLayout`, last `VkAccessFlags`, timeline
  semaphore, value from which the image is ready, last queue family).
- `ExternalImageUpdate { layout, access, semaphore_value, queue_family }`: what the presenter leaves after using the
  image (new layout/access, value the semaphore will be signalled to on completion, queue family that used it).
- `ExternalVulkanImage` trait (Send + Sync): Vulkan image of another component (FFmpeg) on the presenter's device,
  with its sync protocol: lock before submitting commands, wait on the semaphore, signal it to the next value,
  unlock recording the new layout. `lock()` returns the state; `unlock(update)` records `update` (if commands were
  submitted) and unlocks.
- `VulkanFrame { width, height, image_width, image_height, format, device, image }`: NV12 frame in a multi-planar
  Vulkan image (`G8_B8R8_2PLANE_420_UNORM`); visible size vs image size (decoder aligns); `VkFormat`; `VkDevice`
  (must be the presenter's); `image` holds sync and keeps it alive. Equality = same image (`Arc::ptr_eq`).
- `SharedQueueFamily { index, count, flags, video_caps }`: queue family the presenter hands to another component
  (`VkQueueFlags`, `VkVideoCodecOperationFlagsKHR`, 0 if not video).
- `VulkanDeviceShare`: the presenter's `VkDevice`, created with video queues and extensions so the decoder (FFmpeg)
  decodes on it and the presenter imports images without copy. Fields: `get_instance_proc_addr` (from wgpu's
  loader, as address), `instance`, `physical_device`, `device`, enabled instance/device extensions,
  `queue_families`, `timeline_semaphore`, `synchronization2`, `sampler_ycbcr_conversion`,
  `unused_video_extensions` (video maintenance extensions the driver offers and this device does not enable; for
  logging: FFmpeg, on its own device, does use them), `keepalive` (wgpu device, must outlive use).
  - Queue families are in preference order; wgpu's graphics family goes last and only so that images are created
    shared with it (FFmpeg finds a compute and a transfer family first and so never submits to wgpu's queue).

## presenter
- `PresentMode`: `Immediate` (no vsync wait, minimal latency, may tear), `Mailbox` (non-blocking triple buffer, last
  frame wins), `Fifo` (classic vsync; fallback).
- `RenderError`: `SurfaceLost` (surface lost: window minimised or GPU change; recreate it), `SurfaceRejected(s)`
  (adapter can no longer present on the surface: desktop closed the connection with the window; unrecoverable
  without a new connection), `Unsupported(s)` (adapter does not support the request), `Backend(s)` (internal
  graphics backend error). Display texts: "the window surface was lost", "the GPU can no longer show the window:
  …", "unsupported graphics feature: …", "graphics backend error: …".
- `Presenter` trait (Send so it can be built on the UI thread and moved to the present thread): `present_mode`,
  `resize(w, h)`, `set_cursor`, `set_cursor_image(None = fallback square)`, `present(frame)`, `cpu_copies()` (CPU
  memory copies made by the last `present`: uploading planes counts one, importing a Vulkan image none; default 0).
- `NullPresenter`: draws nothing, accepts every frame and returns at once; used by `coroom probe --headless` (the
  caller stamps presentation right after). Reports `presented()`, `last_frame_id()`, `cursor()`, `cursor_image()`.
  Present mode `Immediate`.

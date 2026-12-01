# Unsafe code: coroom-render

Each `unsafe` block of `coroom-render`, keyed by function, with the invariant that makes it sound.

## coroom_render::wgpu::queues::queue_families
- Property query with local structures sized by the first call; each entry's `pNext` chain points to its
  `QueueFamilyVideoPropertiesKHR`, which lives until after it is read.

## coroom_render::wgpu::plan::video_plan
- `as_hal`: the wgpu-hal adapter is only used to query its physical device.
- Property queries on this adapter's physical device (properties, extensions, Vulkan 1.3 features).
- `queue_families`: `instance` and `physical_device` are the adapter's, with Vulkan ≥ 1.3.

## coroom_render::wgpu::device::open_video_device
- `as_hal` adapter: only used to open the device with `open_with_callback`, handed straight to
  `create_device_from_hal` of the same adapter.
- `open_with_callback`: the callback only adds extensions the device supports (checked in `video_plan`), queues of
  existing families and the supported `synchronization2` feature; it removes nothing wgpu requests.
- `create_device_from_hal`: `open` comes from this same adapter and exactly what was opened is requested.
- `device.as_hal`: only handles and lists of the wgpu-hal device are read; it lives as long as `device` (the
  share's `keepalive`).

## coroom_render::wgpu::import::wrap_texture
- `texture_from_raw`: `image` is a multi-planar NV12 `VkImage` of `image_width × image_height` created by FFmpeg on
  this same `VkDevice` (checked in `import`) with sampling usage; with `drop_callback`, wgpu-hal neither destroys
  it nor frees its memory (`External`), and the callback releases the `keepalive` that keeps the `AVFrame` alive
  until then.
- `create_texture_from_hal`: the texture belongs to this device and matches the descriptor; its initial state is
  `RESOURCE` (`SHADER_READ_ONLY_OPTIMAL`) because the barrier recorded afterwards and submitted before any use
  leaves it in that layout.

## coroom_render::wgpu::import::VideoImporter::submit_import
- `as_hal_mut` on the encoder: an image barrier is recorded into this `CommandEncoder`'s open command buffer, not
  used by wgpu meanwhile.
- `add_wait_semaphore`: the timeline semaphore belongs to this device. The barrier submission waits (in all stages,
  so the layout transition is not hoisted) for FFmpeg to finish decoding (`semaphore_value`).
- `add_signal_semaphore`: the next queue submission, the one sampling the image while drawing the UI, signals it to
  the next value when done; that value is recorded in the `AVVkFrame` (FFmpeg waits for it before reusing the
  image).

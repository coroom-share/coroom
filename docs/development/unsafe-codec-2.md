# Unsafe code: coroom-codec (2)

## ffmpeg::vulkan::semaphore::SemaphoreWaiter::wait
`wait` is `vkWaitSemaphores` of the device that created the semaphore; the struct and its lists
live during the call.

## ffmpeg::vulkan::semaphore::buffer_key
`buffer` is a valid (non-null) reference; only `data` is read.

## ffmpeg::import::importer::GpuImporter::prepare
`landed` is an owned frame; only the colour properties used by the conversions are written.

## ffmpeg::import::importer::dmabuf::GpuImporter::new_dmabuf
The `hwctx` of an uninitialised Vulkan frames context is a zeroed `AVVulkanFramesContext`; only its
`usage` is set (sampling and copy), which the offered modifiers support.

## ffmpeg::import::importer::dmabuf::GpuImporter::map_dmabuf_fresh
`mapped` is an owned empty frame; it gets its own reference to the landing context (as
`av_hwframe_map` requires to map "into" that context) and is mapped from `source`, a valid
`AV_PIX_FMT_DRM_PRIME` frame (see `drm_frame`). The mapping keeps a reference to `source`, so its
descriptor and fds live as long as the mapped frame. A null `hw_frames_ctx` returns an error before
mapping.

## ffmpeg::import::drm::drm_frame
- `free_owner`: `opaque` is the `Box<Owner>` set by `drm_frame`; FFmpeg calls it exactly once, when
  the last buffer reference is released.
- Body: `owner` is ours until `av_buffer_create` adopts it (with `free_owner` as destructor); on
  failure it is reclaimed here. `data[0]` points to the descriptor inside the owner, which lives as
  long as the buffer.

## ffmpeg::import::d3d11::Device::new
`SetMultithreadProtected` only flips a device flag. The `hwctx` of an uninitialised D3D11VA device is
a zeroed `AVD3D11VADeviceContext`; FFmpeg releases in `uninit` the device reference it is given
(hence `clone` + `into_raw`, which adds one) and fills the rest (immediate context, video, lock) in
`av_hwdevice_ctx_init`.

## ffmpeg::import::d3d11::Device::pool
The `hwctx` of an uninitialised D3D11 frames context is a zeroed `AVD3D11VAFramesContext`; only
`bind_flags` is set.

## ffmpeg::import::d3d11::Device::copy_into_pool
A D3D11 pool frame carries the pool texture (array) in `data[0]` and its index in `data[1]`; both
textures belong to the same device (checked first), share the BGRA format, and the box fits both.
The immediate context is used with FFmpeg's lock held and with the device's multithread protection,
because the capture uses it from its own thread.

## ffmpeg::import::tests::the_conversion_filters_exist
Lookup in the static filter table with a valid C string.

## ffmpeg::import::tests::drm::the_drm_frame_does_not_hold_the_capture_buffer
`data[0]` of a `drm_frame` frame is its `AVDRMFrameDescriptor`.

## ffmpeg::fingerprint::windows::gpus
`CreateDXGIFactory1` takes no pointers of ours and returns a ref-counted COM interface released when
`IDXGIFactory1` drops. `EnumAdapters1` on a valid factory returns a ref-counted adapter. `GetDesc1`
on a valid adapter writes into a local struct. `CheckInterfaceSupport` gets a GUID pointing to the
`IID` constant of `IDXGIDevice`, valid for the call; DXGI only reads the UMD version, without loading
it or creating devices.

## ffmpeg::fingerprint::windows::registry::Key::drop
`self.0` was opened by `RegOpenKeyExW` and never closed before.

## ffmpeg::fingerprint::windows::registry::Key::open
`wide` is a NUL-terminated string alive for the whole call and `key` is a local that receives the
handle.

## ffmpeg::fingerprint::windows::registry::Key::subkeys
`buffer` and `len` are locals of the declared size; other outputs are omitted (`None`), which the
API allows.

## ffmpeg::fingerprint::windows::registry::Key::value_names
`buffer` and `len` are locals of the declared size; without requesting data (`None`) only the name
is written.

## ffmpeg::fingerprint::windows::registry::Key::value
First call: without a data buffer the API only writes type and size into the given locals. Second
call: `data` has `size` bytes, the size just reported, and `size` says how many are written; if the
value grew in between the API returns `ERROR_MORE_DATA`.

## ffmpeg::scale::Scaler (impl Send)
Context and view are only touched through `&mut self`, so two threads never use them at once;
libswscale does not bind a context to a thread.

## ffmpeg::scale::Scaler::new
`sws_alloc_context` returns a new context (or null) that becomes ours; `flags` and `threads` are
public `SwsContext` fields read when it is configured with the first frame.

## ffmpeg::scale::Scaler::scale_frame
As in `run`; `src` is a frame allocated by `alloc_buffer`, alive for the borrow.

## ffmpeg::scale::Scaler::run
`ctx` is our context; `dst` is an allocated writable CPU frame with the output format and size, and
`src` describes valid planes of the stated size during the call: the view is built in `scale` right
before, with the `RawFrame` borrow alive, and cleared right after. libswscale only reads `src`.

## ffmpeg::scale::Scaler::drop
The context is ours and never used again; `sws_free_context` frees it and nulls the pointer.

## ffmpeg::scale::reducer::planes
`av_frame_get_buffer` allocated at least `linesize × rows` bytes for each plane (the plane's rows for
the frame's format and height); the borrow is tied to `&AVFrame`, which nobody writes while it
lives.

## ffmpeg::scale::view::tag_color
`frame` is an owned frame; only colour enums are written.

## ffmpeg::scale::tests::plane
Plane allocated by `alloc_buffer` with `linesize × rows` bytes.

## mediacodec::android::NdkCodec (impl Send, impl Sync)

`MediaCodec` and `ImageReader` from `ndk` are neither `Send` nor `Sync` only because they hold pointers
(`NonNull`). `AMediaCodec` wraps libstagefright's `MediaCodec`, whose public methods post a message to its
own `ALooper` and wait for the reply (`PostAndAwaitResponse`): calls from several threads are serialized by
the codec itself, and MediaCodec documents releasing output buffers from a thread other than the receiving
one as normal use. Through `&self` only `&self` methods of `ndk` are called (`queue_input_buffer_by_index`,
`input_buffer`, `release_output_buffer*_by_index`, `set_output_surface`) from the decode, presentation and
UI threads; `&mut self` ones (`set_async_notify_callback`, in `configure`) only with exclusive access (the
write lock of `CodecCell`, no other thread inside). `input_buffer` returns `&mut` to the memory of input
buffer `index`, touched only by the decode thread between receiving the index and queueing it. The
`ImageReader` is only touched under its `Mutex`; its callbacks are `Send` and only use the pointer the NDK
passes them. The codec callbacks only touch `Shared` (`Mutex` and `Condvar`). `Sync`: same argument as
`Send`.

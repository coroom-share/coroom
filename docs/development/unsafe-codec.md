# Unsafe code: coroom-codec

Each `unsafe` block of `coroom-codec`, keyed by function, with the invariant that makes it sound. Continued in [unsafe-codec-2.md](unsafe-codec-2.md).

## openh264::requires_nasm

`unsafe extern "C"` declaration of `WelsSampleSad16x16_sse2` (only extern declaration of the
module). It is never called, only linked: a `#[used]` static holds its address so the reference
stays in the binary even though nothing uses it.

## ffmpeg::encoder::rate_control::read_rate_control
`ctx` is an open context we own; only three integers (`bit_rate`, `rc_max_rate`,
`rc_buffer_size`) are read.

## ffmpeg::encoder::ceiling::apply_bitrate (FfmpegEncoder)
`as_mut_ptr` points to the open `AVCodecContext` owned by `session.ctx`; `rc_max_rate` and
`rc_buffer_size` are integers the encoder reads when reconfiguring at the next
`avcodec_send_frame`, and nothing else uses the context now (`&mut self`). The VBV follows the
bitrate: one frame at the new target.

## ffmpeg::encoder::drain::packet_bytes
An `AVPacket` returned by `avcodec_receive_packet` has `data` pointing to `size` valid bytes while
the packet lives; the borrow is tied to the packet.

## ffmpeg::encoder::fill::frame_planes
`av_frame_get_buffer` reserved at least `linesize × rows` bytes for plane `plane` (the plane's rows
for the frame's format and height); the frame is writable (`make_writable`) and nobody else touches
it while these borrows, tied to the `&mut AVFrame`, live. Planes do not overlap.

## ffmpeg::encoder::tests::option_exists (test)
`av_opt_find` walks the option tables of an object with an `AVClass` without modifying it: the
freshly created context (generic options) and, with `AV_OPT_SEARCH_FAKE_OBJ`, a pointer to the
encoder's `priv_class` (private options), which lives as long as FFmpeg.

## ffmpeg::encoder::tests::streams::real_h264_slices_are_split_and_decode (test)
Plane reserved by `alloc_buffer` with `linesize × rows` bytes.

## ffmpeg::filter::HwFilter (impl Send)
The graph and its filters are only touched through `&mut self` (or `&self` to read the output
context), so two threads never use them at once; FFmpeg does not bind a graph to a thread.

## ffmpeg::filter::exists
`avfilter_get_by_name` only reads the static filter table with a valid string.

## ffmpeg::filter::filter
`avfilter_get_by_name` only reads the static filter table with a valid string.

## ffmpeg::filter::HwFilter::new
- `avfilter_graph_alloc` returns a new graph (or null), which becomes ours.
- `graph` is valid; `avfilter_graph_alloc_filter` creates the filter inside the graph (the graph
  frees it).
- `av_buffersrc_parameters_alloc` reserves parameters with defaults, filled in and freed with
  `av_free` after applying them; `buffer` takes its own reference to the hw frames context (it does
  not consume `frames`'s).
- `avfilter_graph_config` runs on a complete graph (input, chain and output linked).

## ffmpeg::filter::HwFilter::link
`outputs` describes the free output of `input` and `inputs` the free input of `output`, as
`avfilter_graph_parse_ptr` requires; names are duplicated with `av_strdup` because
`avfilter_inout_free` frees them; both lists are always freed (even if null after parsing).

## ffmpeg::filter::HwFilter::output_frames
`sink` is a configured `buffersink`; `av_buffersink_get_hw_frames_ctx` returns a borrowed reference
(or null) and `av_buffer_ref` creates an owned one, which becomes ours (`AVHWFramesContext::from_raw`).

## ffmpeg::filter::HwFilter::run
`src` is this graph's `buffer` and `frame` a valid frame of the format and context it was
configured with; with `KEEP_REF` the filter takes its own references. `sink` is this graph's
`buffersink` and `next` an empty frame we own.

## ffmpeg::filter::HwFilter::drop
The graph is ours; `avfilter_graph_free` also frees its filters and nulls the pointer. It is not
used again.

## ffmpeg::device::libva_check
`dlopen` with a static C path only loads (or adds a reference to) libva; `dlsym` looks a symbol up
without calling it; `dlclose` drops the reference. No library code is executed.

## ffmpeg::error::open_codec
Block 1: `ctx` is an unopened context we own; `raw` is null or an `av_dict_set` dictionary whose
ownership was taken with `into_raw`. `avcodec_open2` consumes it and leaves in `raw` a new one (or
null) with what it did not use, both on success and failure. Block 2: `raw` is the dictionary
`avcodec_open2` returned, now ours; the `AVDictionary` frees it on drop.

## ffmpeg::logging::log_warning
The format is a static C string with a single `%s`, which receives `text`, a valid C string for the
whole call; a null context is valid for `av_log`.

## ffmpeg::logging::set_log_level
`av_log_set_level` only writes a libavutil global integer; no invariants.

## ffmpeg::decoder::FrameKeep (Send, Sync)
The `AVFrame` is never read or written, only dropped, and libavutil reference counters are atomic;
no shared access to the frame.

## ffmpeg::decoder::FfmpegDecoder::open
`ctx` is an unopened context we own; `extra_hw_frames` is an integer the hwaccel reads when
creating its pool.

## ffmpeg::decoder::map::FfmpegDecoder::try_map
Block 1: `derived` receives a new reference (or nothing on failure); the device and the source
context are valid references that are not consumed. Block 2: `derived` is the new reference FFmpeg
returned, now ours (wrapped by `AVHWFramesContext::from_raw`). Block 3: `mapped` is an empty frame
of ours given its own reference to the derived Vulkan context; `av_hwframe_map` fills it from
`frame` (unchanged) and keeps a reference to it.

## ffmpeg::decoder::buffer::hw_sw_format
`hw_frames_ctx` of a GPU frame (checked non-null) is a valid reference to an initialized
`AVHWFramesContext`; only `sw_format` is read.

## ffmpeg::decoder::buffer::frame_over
`frame` is ours and has no buffers; `av_buffer_create` wraps `buffer` (which outlives `frame`, per
the function contract) with a no-op destructor (`borrowed_free`: the memory belongs to a `Vec`), and
`av_image_fill_arrays` fills `data` and `linesize` for the frame's format and size within `size`
bytes starting at `buffer` (if it does not fit it returns an error and writes no pointers).

## ffmpeg::decoder::buffer::packet_from
`av_new_packet` allocates `size` bytes (plus FFmpeg's padding) for the freshly created packet,
which is ours; exactly `size` bytes are written into that buffer.

## ffmpeg::decoder::download::frame_planes
A decoded `AVFrame` has at least `linesize[i] × rows` readable bytes in `data[i]` while `frame`
lives (null pointer, zero stride or zero rows are rejected first); they are only read.

## ffmpeg::probe_child::lower_priority
Linux: `setpriority` on the own process (who = 0) touches no memory; on failure the probe keeps
the usual priority. Windows: `GetCurrentProcess` returns a pseudo-handle that need not be closed;
if `SetPriorityClass` fails the probe keeps the usual priority.

## ffmpeg::vulkan::vulkan_hwctx
`device` is an initialized `AVHWDeviceContext`; its `data` is the `AVHWDeviceContext` whose
`type_` is read; for Vulkan its `hwctx` is an `AVVulkanDeviceContext` (pointer returned, not
dereferenced here).

## ffmpeg::vulkan::device::free_shared
FFmpeg calls `free` once, when the last reference of the context is dropped; `user_opaque` is the
`Box<SharedKeep>` set by `device_from_shared` (or null).

## ffmpeg::vulkan::device::device_from_shared
Transmute: `get_instance_proc_addr` is the address of `vkGetInstanceProcAddr` from `wgpu`'s loader
(non-null, checked) with the `PFN_vkGetInstanceProcAddr` signature. Fill block: `device` is a
freshly allocated, uninitialized Vulkan `AVHWDeviceContext`; its `hwctx` is a zeroed
`AVVulkanDeviceContext` (layout in `hw.rs`) filled before `av_hwdevice_ctx_init` as
`hwcontext_vulkan.h` requires. The pointed-to strings and structs live in the `SharedKeep` that the
context itself drops in `free`; addresses of the `Box`es and `Vec` buffers do not change when moved.

## ffmpeg::vulkan::query::handles
`device` is an initialized Vulkan device (checked by `vulkan_hwctx`); only two handles are read.

## ffmpeg::vulkan::query::has_extension
Contract: `hw` must be the `AVVulkanDeviceContext` of an initialized device; then
`enabled_dev_extensions` points to `nb_enabled_dev_extensions` valid strings (or is null with 0).

## ffmpeg::vulkan::query::load_instance
Contract: `hw` is the context of an initialized Vulkan device; its `get_proc_addr` and `inst` are
valid while it lives; instance functions are loaded with that `vkGetInstanceProcAddr`.

## ffmpeg::vulkan::query::adapter_identity
`device` is an initialized Vulkan device; `get_proc_addr`, `inst` and `phys_dev` are valid while it
lives, and `vkGetPhysicalDeviceProperties` only writes the local struct.

## ffmpeg::vulkan::query::drm_modifiers
`device` is an initialized Vulkan device (checked through `type_`); `get_proc_addr`, `inst`,
`phys_dev` valid while it lives. Instance functions are loaded with that `vkGetInstanceProcAddr` and
only property queries with local structs are made; the property list is allocated with the size
the first call returned (and the second count is clamped to it).

## ffmpeg::vulkan::frame::VkFrameAccess (Send, Sync)
The `AVFrame` is only dropped (atomic libavutil refcounts) and its `AVVkFrame` is read or written
with `lock_frame` held, FFmpeg's mechanism to share it across threads; the `Mutex` serializes our
`lock`/`unlock` calls.

## ffmpeg::vulkan::frame::VkFrameAccess::new
An `AV_PIX_FMT_VULKAN` frame has `hw_frames_ctx` pointing to a Vulkan `AVHWFramesContext` (whose
`hwctx` is an `AVVulkanFramesContext`) and `data[0]` to its `AVVkFrame`; only fields are read.

## ffmpeg::vulkan::frame::VkFrameAccess::parts
Checked in `new`: Vulkan frame with frames context and `AVVkFrame`.

## ffmpeg::vulkan::frame::VkFrameAccess::lock
`lock_frame` is FFmpeg's (or the context user's) function to lock this context's `AVVkFrame`; it is
called once per `unlock` (guaranteed by `locked`). With the lock held the first image's fields are
read.

## ffmpeg::vulkan::frame::VkFrameAccess::unlock
The frame is locked by us (`locked`); the layout, access, queue family and semaphore value our
commands will signal are recorded, as `hwcontext_vulkan.h` requires, then it is unlocked.

## ffmpeg::vulkan::semaphore::SemaphoreWaiter::new
`device` is an initialized device; if Vulkan, its `hwctx` has `vkGetInstanceProcAddr`, instance
and device valid while it lives. `vkGetDeviceProcAddr` is loaded and with it `vkWaitSemaphores`
(transmuted to their PFN types).

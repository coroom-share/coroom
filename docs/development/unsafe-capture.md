# Unsafe code: coroom-capture

Each `unsafe` block of `coroom-capture`, keyed by function, with the invariant that makes it sound.

## coroom_capture::wgc::monitors::collect_monitor
`data` is the pointer to `Vec<HMONITOR>` that `list_monitors` passes to `EnumDisplayMonitors`, alive
and not otherwise borrowed during the whole enumeration, which is synchronous and on the same thread.

## coroom_capture::wgc::monitors::list_monitors
- `EnumDisplayMonitors`: the callback only uses `data` as `&mut Vec<HMONITOR>` (see
  `collect_monitor`) and `handles` lives until `EnumDisplayMonitors` returns.
- `GetMonitorInfoW`: `info` is a `MONITORINFOEXW` with correct `cbSize`, starting with a
  `MONITORINFO`, as `GetMonitorInfoW` requires to also return the name.

## coroom_capture::wgc::area::monitor_area
`info` is a local `MONITORINFO` with correct `cbSize`; with an `HMONITOR` that no longer exists the
call just fails.

## coroom_capture::wgc::area::window_area
- `IsWindow` accepts any value; later calls with a window that just closed only fail.
- `DwmGetWindowAttribute`: `rect` is a local `RECT` and its exact size is passed, as
  `DWMWA_EXTENDED_FRAME_BOUNDS` requires.
- `GetWindowRect`: `rect` is a local `RECT` it writes to.

## coroom_capture::wgc::window_list::collect_window
`data` is the pointer to `Vec<u64>` that `list_windows` passes to `EnumWindows`, alive and not
otherwise borrowed during the whole enumeration, which is synchronous and on the same thread.

## coroom_capture::wgc::window_list::list_windows
The callback only uses `data` as `&mut Vec<u64>` (see `collect_window`) and `handles` lives until
`EnumWindows` returns.

## coroom_capture::wgc::window_list::shareable_window
- `IsWindowVisible` / `GetWindow` / `GetWindowLongW`: read-only queries on a window from
  `EnumWindows`; if it closed meanwhile they only fail or return empty values.
- `DwmGetWindowAttribute(DWMWA_CLOAKED)`: writes a `DWORD` into `cloaked`, local and of the given
  size.
- `GetWindowThreadProcessId`: `pid` is a local `u32` it writes the process id to.
- `GetWindowTextLengthW`: only reads the title length.
- `GetWindowTextW`: `buffer` is a local slice; the API writes at most `buffer.len()` characters
  including the final nul.

## coroom_capture::wgc::window_list::app_key_for_pid
- `OpenProcess`: opens the process only for limited queries; the `HANDLE` is closed below.
- `QueryFullProcessImageNameW`: `buffer` has `size` characters of capacity and `size` is local; the
  API writes the path and leaves its length without the nul in `size`.
- `CloseHandle`: `process` is the `HANDLE` opened above, not used afterwards.

## coroom_capture::wgc::device::create_device
Output pointers point to local `Option`s alive during the call; with no explicit adapter the default
one is used with the hardware driver.

## coroom_capture::wgc::device::shared_device
`GetDeviceRemovedReason` only queries the device state.

## coroom_capture::wgc::device::winrt_device
`dxgi` is a valid `IDXGIDevice` obtained from the freshly created D3D11 device.

## coroom_capture::wgc::cursor::cursor_state
`info` is a local `CURSORINFO` with correct `cbSize`, as `GetCursorInfo` requires.

## coroom_capture::wgc::cursor::bitmap_size
`bitmap` is a live `HBITMAP` (from `GetIconInfo`, not yet freed) and `info` is a local `BITMAP` of
the size passed.

## coroom_capture::wgc::cursor::read_bits
`hdc` is the screen DC and `bitmap` a live bitmap not selected into any DC; `pixels` has
`width × height × 4` bytes, exactly what an uncompressed 32-bit header with those dimensions requires,
and `info` is local.

## coroom_capture::wgc::cursor::cursor_shape
- `GetIconInfo`: `cursor` is the `HCURSOR` just returned by `GetCursorInfo`; it writes into `icon` and
  creates copies of its bitmaps, freed below with `DeleteObject`.
- `GetDC(None)`: the screen DC, returned with `ReleaseDC` below.
- Cleanup: returns the screen DC obtained above and frees the bitmaps `GetIconInfo` created (the color
  one may be null for monochrome cursors).

## coroom_capture::wgc::copier::FrameCopier::copy
- `IDirect3DDxgiInterfaceAccess::GetInterface`: the surface of a `Direct3D11CaptureFrame` is a D3D11
  texture of the device the pool was created with; `GetInterface` only does `QueryInterface`.
- `GetDesc`: `desc` is a local description it writes into.

## coroom_capture::wgc::copier::cpu::FrameCopier::staging
`staging_desc` is a valid staging texture description of the same size and format as the captured
one; the output pointer points to a local `Option`.

## coroom_capture::wgc::copier::cpu::FrameCopier::read_cpu
- `CopyResource` + `Map`: both textures are of the same device, size and format; the immediate
  context is only used by this callback, which the pool never runs concurrently with itself.
- `slice::from_raw_parts`: while the `Map` lasts, `pData` points to `RowPitch × Height` readable
  bytes of the staging texture (`desc.Height >= height`).
- `Unmap`: unmaps the same subresource that was mapped; `bytes` is no longer used.

## coroom_capture::wgc::clock::instant_from_qpc
`QueryPerformanceCounter` and `QueryPerformanceFrequency` write into the local integers passed; they
do not fail since Windows XP.

## coroom_capture::wgc::capturer::WgcCapturer::new
`SetProcessDpiAwarenessContext` has no preconditions; if the process already has a DPI context it
fails without changing anything.

## coroom_capture::wgc::capturer::session::WgcCapturer::start_monitor
`monitor.handle` comes from `EnumDisplayMonitors` in this same call.

## coroom_capture::wgc::capturer::session::WgcCapturer::start_window
- `IsWindow` accepts any value (also inside the `CreateForWindow` error mapping).
- `CreateForWindow`: `window` existed just above; if it closed meanwhile, `CreateForWindow` only
  fails.
- `IsIconic` accepts any window; this one existed above.

## coroom_capture::wgc::capturer::fullscreen::WgcCapturer::check_window
- `IsWindow` accepts any value.
- `GetForegroundWindow` has no preconditions.
- `MonitorFromWindow`: `window` exists (checked above); with one that just closed it returns the
  nearest monitor.

## coroom_capture::pipewire::buffer::BufferPtr (impl Send, impl Sync)
The pointer is only dereferenced on this stream's PipeWire threads: the data thread takes and reads it in `process`, and the main loop, which receives it through the channel, calls `pw_stream_queue_buffer`; other threads only move it. `Sync` for the same reason: nobody dereferences it outside the PipeWire threads.

## coroom_capture::pipewire::buffer::Dequeued::next
Called from the stream's own `process` callback (PipeWire data thread); the returned pointer, if non-null, is ours until it goes back to the stream with `pw_stream_queue_buffer` (through the `release` channel, when `Dequeued` or its `BufferRelease` drops). Reading `user_data`: `raw` is a valid freshly dequeued `pw_buffer`; `user_data` is written by `add_buffer` before the buffer can leave the stream.

## coroom_capture::pipewire::buffer::Dequeued::spa_buffer
`raw` is a valid `pw_buffer` while we hold it.

## coroom_capture::pipewire::buffer::Dequeued::datas
`spa_buffer` has `n_datas` `spa_data` in `datas`, valid while we hold the buffer (null/empty checked); `Data` is `#[repr(transparent)]` over `spa_data` (same as `pipewire::buffer::Buffer::datas_mut`).

## coroom_capture::pipewire::buffer::Dequeued::pts
`spa_buffer_find_meta_data` looks for a `SPA_META_Header` meta of at least that size; if found it points to a valid `spa_meta_header` while we hold the buffer, and only its `pts` is read.

## coroom_capture::pipewire::buffer::Dequeued::cursor
`spa_buffer_find_meta_data` looks for a `SPA_META_Cursor` meta of at least `spa_meta_cursor` size; `MetaCursor` is `#[repr(transparent)]` over `spa_meta_cursor` (same as `Buffer::find_meta`); the reference lives no longer than `&self`.

## coroom_capture::pipewire::state::add_buffer
`buffer` is the `pw_buffer` PipeWire just added, valid during this callback; `user_data` is ours (pipewire-rs does not use it). Reading the memory type: only the type of the first plane is read, with null and `n_datas == 0` checked.

## coroom_capture::pipewire::process::dmabuf_planes
`raw` is the DMA-BUF descriptor of the PipeWire buffer, open while the buffer has not returned to the stream (we retain it); `try_clone_to_owned` does `dup` and the duplicate is ours.

## coroom_capture::pipewire::process::shm_pixels
With `MAP_BUFFERS`, PipeWire keeps the plane's shared memory (`data`, `maxsize` bytes) mapped while we hold the buffer, which is not returned before the end of the `process` callback; it is only read (null checked).

## coroom_capture::pipewire::stream::setup (release receiver closure)
`buffer` is a `pw_buffer` that `process` dequeued from this stream and has not returned (see `Dequeued`) and is still alive: it is in `live` with the same id and `remove_buffer` cannot remove it while we hold the lock. It always returns from this loop, the only one that returns buffers, so the returned-buffer queue has a single producer; the stream stays alive while this receiver is attached to the loop (it is detached before the stream is dropped).

## coroom_capture::pipewire::stream::update_params_raw
`stream` is this loop's stream, alive while `main_loop.run()` has not returned (this callback runs inside it), and `pods` points to valid pods of `params` during the call.

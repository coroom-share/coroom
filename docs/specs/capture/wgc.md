# coroom-capture: wgc, wgc::monitors, wgc::area, wgc::window_list, wgc::sample, wgc::device, wgc::cursor, wgc::clock, wgc::copier, wgc::copier::cpu, wgc::capturer

## wgc

Windows capture with Windows.Graphics.Capture (`windows` crate). Module root; `#![allow(unsafe_code)]`
because Win32 and COM calls are `unsafe` (each block's invariant is listed below).

- `WgcCapturer::targets`: monitors from `EnumDisplayMonitors` named via `GetMonitorInfoW`, primary
  first.
- `start`: `GraphicsCaptureItem` of the monitor via `IGraphicsCaptureItemInterop`, D3D11 device
  (`D3D11CreateDevice` with `BGRA_SUPPORT`) wrapped in `IDirect3DDevice`,
  `Direct3D11CaptureFramePool::CreateFreeThreaded` in `B8G8R8A8UIntNormalized`, without the yellow
  border and without the cursor in the image when the API allows (Windows 10 2004 and 11).
- `FrameArrived` (on a system thread) puts the frame in the mailbox: the last one wins.
  - With `GpuFrames::D3D11`, zero copy: `FramePixels::D3D11` with the frame texture, the device and
    the `Direct3D11CaptureFrame` itself, which does not return to the WGC pool until the encoder has
    copied it (on the GPU) to its hw frames.
  - Otherwise (fallback, or `COROOM_ZERO_COPY=0`), copies the texture to a staging texture, maps it
    and copies the BGRA to CPU.
  - With HDR requested (`set_options`), the pool uses `R16G16B16A16Float` (linear scRGB: what WGC
    gives with an HDR display, and floating-point SDR otherwise) and the frame goes to CPU as
    `FramePixels::Rgba16F` (never the texture path). Zero copy is only used for 8-bit BGRA (what the
    encoders import).
- WGC delivers every monitor refresh (`MinUpdateInterval` of 1 ms on Windows 11 24H2; earlier
  versions already deliver per event at that rate) and `FramePacer` keeps those matching the
  `max_fps` cadence by their `SystemRelativeTime`. Rationale: a minimum interval of `1 / max_fps`
  rounded to a multiple of the refresh: 60 fps on a 144 Hz monitor gave 48.
- The cursor is read with `GetCursorInfo` and travels as metadata; when its `HCURSOR` changes, the
  shape is read with `GetIconInfo` + `GetDIBits` (color with alpha, color with mask, or monochrome
  with AND/XOR masks) and converted to RGBA.

Constants:

| Name | Value | Meaning |
|---|---|---|
| `BUFFERS` | 2 | Pool buffers on the CPU path (each frame is copied and released immediately). |
| `GPU_BUFFERS` | 3 | Pool buffers with textures for the encoder: one in the mailbox, one in the channel to the encoder, one free for capture. |
| `FULLSCREEN_GRACE` | 2 s | Time without content after which a fullscreen window falls back to its monitor. |
| `WINDOW_POLL` | 250 ms | How often the window is checked (closed, fullscreen) while waiting for frames. |

- `support_status()`: `Ok("Windows.Graphics.Capture supported")`, or
  `Unsupported("this Windows does not support Windows.Graphics.Capture")`, or a backend error.
- `backend(context, err)`: `CaptureError::Backend("{context}: {err}")`.
- `hwnd(id)` / `hmonitor(id)`: an `HWND`/`HMONITOR` stored as a number: the handle is system-global,
  not a pointer of this process, and storing it as `u64` keeps the holding types `Send`.
- Public re-exports: `WgcCapturer`, `ScreenArea`, `captured_area`, `list_windows`, `support_status`.

## wgc::monitors

- `Monitor { handle, name, primary }` (private): a connected monitor.
- `list_monitors()`: enumerates with `EnumDisplayMonitors` (error "EnumDisplayMonitors could not
  enumerate the monitors"); name is `szDevice` without the `\\.\` prefix, or `Monitor N` if
  `GetMonitorInfoW` fails; the primary gets the suffix " (primary)" and is sorted first.

## wgc::area

- `ScreenArea { left, top, width, height }` (public): rectangle in virtual-desktop coordinates, in
  physical pixels; width and height > 0. `covers(other)`: whether `self` fully contains `other`.
- `Source` (private): what is captured, `Monitor(HMONITOR as u64)` or `Window(HWND as u64)`, to
  compute its rectangle on demand (`area()`).
- `monitor_area(monitor)`: `rcMonitor` from `GetMonitorInfoW`.
- `window_area(window)`: the visible window rectangle without the shadow
  (`DWMWA_EXTENDED_FRAME_BOUNDS`, which is what WGC captures), falling back to `GetWindowRect`;
  `None` if the window no longer exists.
- `ACTIVE: Mutex<Option<(generation, Source)>>`: the process's active capture, with its generation so
  an old `stop` does not clear another capture's entry. `GENERATION`: generation counter.
- `captured_area()`: rectangle the process is capturing now in virtual-desktop coordinates (the
  monitor, the window wherever it is now, or the fallback monitor of a fullscreen window), computed
  on each call to follow a moving window. `None` without a capture or if the window is gone. The
  host's absolute mouse injection uses it to map frame coordinates to the screen, and the cursor
  position sent with each frame is relative to it.

## wgc::window_list

- `list_windows()`: top-level windows from `EnumWindows` a user would want to share, sorted by
  lowercase title. Kept: visible, not cloaked by DWM (`DWMWA_CLOAKED`), no owner, not a tool window
  (`WS_EX_TOOLWINDOW`), non-empty trimmed title, and from a process other than coroom.
- `app_key_for_pid(pid)`: application key, the lowercase executable name with extension
  (`eldenring.exe`), via `QueryFullProcessImageNameW`. Must match
  `coroom_audio::wasapi::app_key_for_pid` (per-app audio).
- Window capture (`start` with `CaptureTarget::Window`): `CreateForWindow`. When the content size
  changes (window resized), the callback itself recreates the pool with `Recreate` at the new size;
  meanwhile the frame is cropped to the content. If the window closes (`Closed` event of the
  `GraphicsCaptureItem`, or `IsWindow` false while waiting for frames) capture ends with
  `CaptureError::TargetLost`.

## wgc::sample

- `Watch { frames, content }`: what the callback counts for the fullscreen heuristic: frames received
  and whether any had content (CPU path only, where pixels can be inspected).
- `has_content(data, width, height, stride, bpp)`: whether any point of an 8 × 8 grid is not black.
  `bpp` is 4 (8-bit BGRA: any of B, G, R > 8) or 8 (`f16` RGBA: any channel magnitude above ~1/128,
  i.e. unsigned bits > 0x2000).
- `signature(...)`: FNV-1a over a 32 × 32 pixel grid; two frames with the same signature count as
  repeated (`SourceCounters::repeated`). Enough for logging: a change that touches no grid point
  counts as repeated.

## wgc::device

- `create_device()`: `D3D11CreateDevice` on the default adapter, hardware driver, `BGRA_SUPPORT`;
  error "D3D11CreateDevice returned no device" if outputs are empty.
- `shared_device()`: one D3D11 device for every capture of the process. Rationale: the encoder only
  imports textures without copying if they come from its own device, and it takes it from the first
  capture; if each capture created its own, changing source with the room open would break the import
  ("the texture belongs to another D3D11 device") and close the room. If the device was lost (driver
  reset, `GetDeviceRemovedReason` fails), a new one is created (warn log).
- `winrt_device(device)`: wraps the D3D11 device as WinRT `IDirect3DDevice` via `IDXGIDevice` and
  `CreateDirect3D11DeviceFromDXGIDevice`.

## wgc::cursor

- `cursor_state(origin)`: cursor position relative to the captured area's origin, visibility
  (`CURSOR_SHOWING`), `shape_id` = `HCURSOR` value, plus the `HCURSOR`.
- `cursor_shape(cursor, shape_id)`: shape as RGBA cropped to `CURSOR_MAX_SIDE`, hotspot clamped,
  filtered with `CursorShape::is_valid`. Bitmaps read as top-down 32-bit BGRA (negative height; GDI
  converts from its format). Cases: monochrome (no color bitmap): AND mask on top and XOR below,
  `mask_h / 2` rows each; AND=0/XOR=0 black, AND=0/XOR=1 white, AND=1/XOR=0 transparent, AND=1/XOR=1
  (invert what is below, not reproducible) opaque grey. Color without any alpha: the AND mask says
  which pixels are transparent. Then BGRA → RGBA and crop.

## wgc::clock

- `instant_from_qpc(relative, now)`: the `Instant` matching `relative` (the frame's
  `SystemRelativeTime`, on the `QueryPerformanceCounter` clock), computed from the current QPC as
  `now - (qpc_now - relative)`. `None` if the stamp is in the future or older than one second (not
  this clock, or the frame lagged).

## wgc::copier

`FrameCopier`: state of the `FrameArrived` callback: device and immediate context, cached staging
texture, frame counter shared with the capturer (continues across captures, also when switching to
the monitor), `Source` (cursor position is relative to its rectangle), mailbox, pool format, buffer
count and size (to recreate it when the content changes), optional fullscreen `Watch` (window capture
only), last cursor shape (re-read when the `HCURSOR` changes), `gpu` (deliver the texture instead of
copying), `hdr` (pool in `R16G16B16A16Float`, 8 bytes per pixel, `Rgba16F`), `FramePacer` (which
monitor refreshes are delivered for the requested cadence), last CPU frame signature.

`copy(pool)` per frame:
1. `TryGetNextFrame`; count it as arrived.
2. Without a timestamp (should not happen) every frame is delivered: the encoder takes the last one.
   A cadence changed while running (`Mailbox::take_max_fps`) rebuilds the pacer, choosing other
   refreshes among those arriving. Frames the pacer rejects are closed and counted as paced out.
3. `captured_at` is the compositor's stamp (`SystemRelativeTime`, the QPC clock) if recent;
   otherwise the callback arrival.
4. If the content size differs from the pool size (window resized), recreate the pool at the new
   size; the pool is free-threaded, so it can be recreated from its own callback; frames already
   delivered keep their textures. Frames with zero size are skipped.
5. If the session asked for CPU memory while running (`set_gpu_frames(Off)` → `Mailbox::shm_only`),
   the texture is copied as usual: the pool and the WGC session stay the same. GPU path: count the
   frame for the watch, hand the texture and the frame (which retains it) to the encoder,
   `cpu_copies = 0`.

## wgc::copier::cpu

- `staging(desc)`: cached staging texture (`D3D11_USAGE_STAGING`, CPU read) of the captured size and
  format, recreated on size change; error "CreateTexture2D returned no texture".
- `read_cpu(frame, texture, desc, width, height)`: `CopyResource` to staging, `Map`, copy rows into a
  buffer from the process pool (`crate::pool`, no per-frame allocation), `Unmap`, release the WGC
  frame. Error "the mapped texture does not have the expected size" if the mapping is null or the row
  pitch is too small. Updates the watch (frames, content), counts repeated frames by signature (WGC
  also delivers a frame when only the cursor moves: if the window does not redraw, all are equal and
  the log counts it), returns `Bgra` or `Rgba16F` with a tight stride. `cpu_copies = 1` (`Map` +
  staging copy).

## wgc::capturer

- `Running` (private): live parts of a running capture: pool, session, item, `FrameArrived` and
  `Closed` tokens, mailbox, generation registered in `ACTIVE`, captured window (`HWND` as number, also
  after switching to its monitor), `gpu` (delivers GPU textures, pixels cannot be inspected), armed
  fullscreen watch (start instant + counters).
- `WgcCapturer` (public, `Default`, `Send`): monitor and window capturer.
  - `new()`: creates an idle capturer. Sets the process to per-monitor DPI aware v2 if nobody did
    before (the winit window already does; `coroom host` without a window does not): `GetCursorInfo`
    cursor positions and monitor rectangles must be in physical pixels like the frame. With scaling
    other than 100 % they were logical and the guest cursor drifted, more towards the corners.
  - `targets()`: monitors as `CaptureTarget::Monitor` with id = `HMONITOR` value.
  - `start(target)`: stops any capture, then monitor or window capture.
  - `next_frame()`: loops `next_frame_timeout(WINDOW_POLL)`.
  - `next_frame_timeout(timeout)`: waits on the mailbox; for windows in slices of `WINDOW_POLL`, and
    between slices checks the window (`check_window`). Error "the capture is not started" if idle.
  - `stop()`: removes handlers, closes session and pool, clears `ACTIVE` only if it holds this
    capture's generation.
  - `set_gpu_frames(frames)`: with `D3D11`, the next capture delivers textures without CPU copies
    (`COROOM_ZERO_COPY` = `0`/`off`/`no`/`false` prevents it). With `Off`, a running capture switches
    to CPU copies from the next frame, without restarting the WGC session.
  - `set_options(options)`: minimum interval between frames and, with `hdr`, capture in
    `R16G16B16A16Float`. With capture running, the cadence changes immediately (among arriving
    refreshes); HDR at the next start.
  - `Drop` stops the capture.

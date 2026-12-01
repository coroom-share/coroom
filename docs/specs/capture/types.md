# coroom-capture: platform, share, cursor, frame, frame::gpu, error, portal, capturer

## platform

Private, one file per configuration selected with `#[path]` from the crate root:
`platform/pipewire.rs` (Linux + `pipewire`), `platform/wgc.rs` (Windows + `wgc`), `platform/none.rs`
(everything else). Each exposes `BACKEND: Option<Backend>` and the functions the crate root forwards
to (`screen_capturer`, `screen_capturer_sharing_input`, `share_targets`, `screen_capturer_restoring`,
`share_capturer`, `pick_share`, `probe`).

## share

- `CaptureTarget`: what is captured. `Monitor { id, name }`: opaque backend monitor id and a display
  name for the UI. `Window { id, title, app }`: opaque window id, title, and `app`, the key of the
  owning application, the same one per-app audio uses (`coroom_audio::PlayingApp::key`) to tag its
  audio; `None` if unknown.
- `ShareKind`: `Screen` (default, a whole monitor) or `App` (a single window; if it cannot be
  captured the backend falls back to its monitor).
- `ShareChoice { kind, target, restore_token }`: what is shared. `target` comes from `share_targets`
  or `pick_share`; `None` means the system chooses at start (portal dialog) or, if `share_targets`
  returns targets, the first one. `restore_token` is the portal token from `pick_share`: at start the
  portal repeats that choice without asking (if the desktop cannot, it shows its picker again).
- `PickedShare { target, restore_token }`: what the user chose in the system picker before opening
  the room; `target` carries what the system says about it (on Wayland only the size).
- `RestoreTokenSink = Box<dyn FnMut(Option<String>) + Send>`: who the backend tells about the portal
  restore token (Linux) at capture start, so whoever stores it between runs stays current:
  `Some(token)` is valid for next time (the portal issues a new one on every start, also when
  restoring); `None` means the stored one no longer worked (the portal could not restore it and had
  to ask) and must be forgotten. Backends without a portal never report.
- `Chosen` (private) + `chosen(inner, target)`: wraps `inner` so `Capturer::targets` returns only the
  chosen target; the session captures the first target, so it captures what the UI chose. Without a
  target returns `inner` unchanged. Only used on Windows (only Windows offers targets in the UI).

## cursor

- `CursorState { x, y, visible, shape_id }`: cursor position in frame pixels, visibility, and the id
  of the current shape (changes when the cursor image changes). The guest draws it locally.
- `CURSOR_MAX_SIDE = 256`: maximum side of a cursor shape delivered by backends (larger ones are
  cropped).
- `CursorShape { shape_id, width, height, hotspot_x, hotspot_y, rgba }`: non-premultiplied 8-bit
  RGBA, row by row, `width × height × 4` bytes, with its hotspot (the pixel that marks the
  `CursorState` position). `width`/`height` at most `CURSOR_MAX_SIDE`.
  - `is_visible()`: any pixel not fully transparent. A game that hides the cursor may give it a
    transparent image instead of removing it.
  - `is_valid()`: size > 0 and ≤ `CURSOR_MAX_SIDE`, hotspot inside, `rgba.len()` matches.
- `CursorUpdate { cursor, shape }`: cursor state plus an optional new shape, returned by
  `Capturer::take_cursor`.

## frame

- `Release = Arc<dyn Any + Send + Sync>`: something that keeps the GPU image alive (the PipeWire
  buffer, the WGC frame); dropping the last `Arc` returns it to its producer.
- `FramePixels`:
  - `Bgra { data, stride }`: CPU memory, 4 bytes per pixel in B, G, R, A order (or X: the fourth byte
    is ignored); rows of `stride` bytes each with `width × 4` useful bytes at the start.
  - `Rgba16F { data, stride }`: HDR CPU memory, half-float RGBA (`f16` little-endian, 8 bytes per
    pixel) in linear scRGB, 1.0 = 80 nits (WGC `R16G16B16A16Float`, PipeWire `RGBA_F16`); rows with
    `width × 8` useful bytes.
  - `DmaBuf(Arc<DmaBufFrame>)` (unix): PipeWire DMA-BUF.
  - `D3D11(Arc<D3D11Frame>)` (windows): WGC D3D11 texture.
  - `is_gpu()`: true for anything except `Bgra`/`Rgba16F`.
- `CaptureOptions { max_fps, hdr, max_size }` (default 60 fps, no HDR, no max size):
  - `max_fps`: wanted maximum frame rate (PipeWire proposes it to the compositor as `framerate` and
    `maxFramerate`; WGC as minimum interval between frames on Windows 11 24H2).
  - `hdr`: floating-point HDR capture (`Rgba16F`) if the backend and display provide it; otherwise
    the usual one.
  - `max_size`: wanted maximum size (width × height). Applied by backends that choose their image
    size (the synthetic one: its own, reduced to fit); screen capture delivers the source size (the
    encoder opens with whatever arrives).
- `GpuFrames`: GPU images requested from capture (those the encoder imports without copying).
  `Off` (default, CPU memory only); `DmaBuf { modifiers }` (Linux PipeWire; DRM modifiers the encoder
  accepts for `XRGB8888`/`ARGB8888`, in preference order); `D3D11` (Windows WGC textures).
- `CapturedFrame`: `frame_id` (increasing, accompanies its per-stage timestamps), `width`, `height`,
  `captured_at` (capture instant, first pipeline timestamp), `cursor` (if known), `cursor_shape` (if
  known; the same `Arc` while unchanged), `pixels`, `cpu_copies` (copies of the image in CPU memory
  to deliver it, from shared memory or the staging texture; 0 with GPU images or CPU-generated ones).

## frame::gpu

- `DmaBufPlane { fd, offset, stride }` (unix): owned fd (a `dup` of PipeWire's, closed on drop),
  plane offset in the object in bytes, bytes per row.
- `DmaBufFrame { planes, modifier, fourcc, width, height, release }` (unix): planes (one for 32-bit
  RGB formats), negotiated DRM modifier, DRM format (`XR24`, `AR24`, `XB24` or `AB24`), size, and
  `release`: the PipeWire buffer, which does not return to the compositor while alive (so the image
  is not overwritten while being encoded). `Debug` prints modifier and fourcc in hex. Two frames are
  equal if they point to the same descriptors (raw fd, offset, stride) with the same layout.
- `D3D11Frame { texture, subresource, device, release }` (windows): `DXGI_FORMAT_B8G8R8A8_UNORM`
  texture of Windows.Graphics.Capture, the subresource holding the image, the capture device (the
  encoder uses the same one, without sharing textures), and `release`: the
  `Direct3D11CaptureFrame`, so the texture does not return to the WGC pool while alive. Equality:
  same texture pointer and subresource.

## error

- `CaptureError`: `PermissionDenied` (user refused capture permission, e.g. in the `ScreenCast`
  portal; "capture permission denied"), `TargetLost` (monitor disconnected, window closed; "the
  monitor or window no longer exists"), `Unsupported(String)` (platform/compositor does not support
  this backend; "capture not supported: …"), `Backend(String)` (internal backend error; "capture
  backend error: …"). Implements `Error`.
- `Backend`: backend compiled into this binary: `Synthetic` (always available, name "synthetic"),
  `PipeWire` ("PipeWire (ScreenCast portal)", Linux), `Wgc` ("Windows.Graphics.Capture"). `name()`
  gives the readable name.

## portal

- `EisSocket { fd, area }`: EI protocol (libei) socket of the `RemoteDesktop` portal session that the
  capture opens (fd only on unix), plus what the user picked in the portal picker.
- `SharedArea`: desktop zone being streamed, in compositor logical coordinates. `Unknown` (default,
  the portal did not say); `Monitor { x, y, mapping_id }` (top-left corner; `mapping_id` is the stream
  id the compositor repeats in that monitor's EI region, recent portals: the safe way to match them
  with several monitors); `Window { width, height }` (logical size; Wayland does not say where it is).
- `RemoteDesktopShare { rx }` (`rx` crate-visible, built by `pipewire`): delivery of the EI socket
  when the user accepts the portal. `wait(timeout)` waits at most `timeout` (capture opens when the
  session starts). Errors: "the RemoteDesktop portal did not answer in time" (timeout), "the capture
  ended without opening the portal session" (sender dropped).

## capturer

`Capturer: Send` (each backend lives on its own capture thread). Object safe.

| Method | Contract |
|---|---|
| `targets()` | Monitors and windows that can be captured. |
| `start(target)` | Start capturing `target`. May ask the user for permission. |
| `next_frame()` | Wait for the next frame presented by the game. |
| `next_frame_timeout(timeout)` | Like `next_frame` but waits at most `timeout`; `Ok(None)` if nothing arrived (event capture delivers nothing while the screen does not change). Default delegates to `next_frame`, which already returns on time for fixed-cadence sources; event backends override it. |
| `stop()` | Stop and release backend resources. |
| `set_gpu_frames(frames)` | Request GPU images for the next captures started and, where the backend can, for the running one: with `Off`, PipeWire and WGC switch to CPU memory without restarting (the session asks this when the negotiated encoder cannot read their images). Backends without them ignore it. Returns what the backend will try; default `Off`. |
| `set_options(options)` | Options for the next captures started and, where possible, the running one (cadence: synthetic changes its own; PipeWire and WGC pick other frames from those arriving, never above what they negotiated at start; max size: synthetic only). Returns what it will try; default: without HDR. |
| `start_may_wait_for_user()` | Whether `start` may block on the user (PipeWire portal dialog): then the caller sets no deadline. Others start quickly; if they take long something hung. Default false. |
| `shares_nothing()` | Whether this source shares nothing (`idle::IdleCapturer`: voice-only room or after "Stop sharing"): the session announces it to guests and does not repeat the last frame. Default false. |
| `take_cursor()` | Pending cursor update, if the backend reports cursor separately. Default `None`. |

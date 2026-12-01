# coroom-capture: pipewire, pipewire::portal, pipewire::restore, pipewire::screencast, pipewire::input, pipewire::session, pipewire::diag, pipewire::buffer, pipewire::cursor, pipewire::pixels, pipewire::format, pipewire::params, pipewire::negotiate, pipewire::state, pipewire::process, pipewire::stream, pipewire::running, pipewire::capturer

## pipewire

Linux capture through the `ScreenCast` portal (`ashpd`) and PipeWire, in DMA-BUF or shared memory.
Compiled with feature `pipewire` on Linux only. It is a native backend, so the module root carries
`#![allow(unsafe_code)]` (workspace denies `unsafe_code`); the unsafe parts keep a `pw_buffer` past the
`process` callback (`dequeue_raw_buffer` / `pw_stream_queue_buffer`) and `dup` its DMA-BUF descriptors,
because the safe `pipewire` API always returns the buffer when it is dropped.

Overall flow:
- The portal is spoken to from a `portal` thread running a single-threaded `tokio` runtime, which keeps
  the session (and its D-Bus connection) alive while the capture lasts. Source types `Monitor | Window`;
  cursor as metadata if the portal announces it (otherwise hidden); `persist_mode` with an optional
  restore token (`PipeWireCapturer::with_restore_token`).
- **Host input** (`PipeWireCapturer::share_remote_desktop`): first the `ScreenCast` session alone, with
  the desktop's monitor/window picker; then a separate keyboard+pointer-only `RemoteDesktop` session
  (`persist_mode` and its own token in `SelectDevices`) whose `ConnectToEIS` gives the libei socket
  (`RemoteDesktopShare`), together with the chosen area (`SharedArea`) to place the pointer. A single
  `RemoteDesktop` session with the sources on top is not used: KDE's dialog for that case only asks for
  permission and streams every monitor, without letting the user pick one monitor or a window. If the
  desktop has no `RemoteDesktop` portal or the user refuses, capture continues and the EI hand-off fails
  with the reason.
- With the fd and node id, a `pipewire` thread runs `pipewire::main_loop` with a `Stream` connected to
  the node and cursor metadata (`SPA_META_Cursor`, with the shape bitmap when it changes, converted to
  RGBA).
- **Formats** (`EnumFormat`), in order of preference: with `GpuFrames::DmaBuf`, `video/raw` BGRx or
  BGRA with property `SPA_FORMAT_VIDEO_modifier` flagged `MANDATORY | DONT_FIXATE` and the list of
  modifiers the encoder imports; then always BGRx, BGRA, RGBx or RGBA without modifier (shared memory).
  PipeWire DMA-BUF negotiation has two rounds: the compositor answers (`param_changed`) with the
  modifiers it can allocate, **unfixated**, and the client must fixate one by re-announcing the format
  with that single modifier (and the fallback formats behind it) through `update_params` (`negotiate`);
  buffers are requested only once the format is fixated. If the compositor fails to allocate with that
  modifier it renegotiates (another list, or shared memory) and the cycle repeats. Every stream state,
  format and buffer is logged at `info`, and if no frame arrives within `FIRST_FRAME_TIMEOUT` the
  capture fails saying which state/format it was stuck in. If CPU images are requested while running
  (`Capturer::set_gpu_frames` with `GpuFrames::Off`: the negotiated encoder does not import DMA-BUF),
  the stream re-announces only the modifier-less formats with `update_params` and the compositor
  renegotiates to shared memory without cutting the capture or going through the portal again.
- **Buffers**: `SPA_DATA_DmaBuf` if the negotiated format has a modifier; otherwise `MemPtr | MemFd`.
- **`process`**: with DMA-BUF the buffer is **not** returned to PipeWire when the callback exits: its
  descriptors are `dup`ed into a `FramePixels::DmaBuf` whose `release` returns it to the compositor (via
  a `pipewire` channel to the loop thread) when the encoder is done, so the image is not overwritten
  while encoding. 4 to 16 buffers are requested so the compositor does not run out. In shared memory the
  callback copies the image to BGRA (one CPU copy) and returns the buffer at once. The frame goes to a
  single-slot mailbox: the latest wins.

Constants:

| name | value | meaning |
|---|---|---|
| `PROBE_TIMEOUT` | 3 s | max time to probe the portal in `coroom doctor` (`portal_status`) |
| `PORTAL_TIMEOUT` | 10 s | max wait for portal calls that do not wait on the user (connect, read versions, open the PipeWire socket, close a session) |
| `DIALOG_TIMEOUT` | 180 s | max wait for a whole portal session including the user's choice dialog; if it expires the dialog was never shown or nobody answered |
| `FIRST_FRAME_TIMEOUT` | 5 s | time without any frame after the stream starts after which the capture fails with what is known (state, format, buffers), only if the stream never reached `Streaming` or has no buffers; a running stream with buffers and no frames is a source that does not repaint (hidden window, or no damage on a compositor that only sends changes): logged once, keep waiting |
| `MAX_PTS_AGE` | 1 s | max age of the compositor timestamp accepted to date a frame; older (or future) uses the arrival time |
| `CURSOR_BITMAP_SIDE` | 64 | default side of the cursor bitmap reserved in the metadata |

- `backend(what)`: `CaptureError::Backend(what.to_string())`.
- Public API (unchanged paths): `pipewire::{PipeWireCapturer, TARGET_NAME, portal_status, pick}`.

## pipewire::portal

- `TARGET_NAME` (pub): name of the single target, "Chosen in the portal dialog"; the portal shows the picker.
- `Sources`: `BitFlags<SourceType>` offered by the portal dialog. `sources(kind)`: `Screen` → `Monitor`, `App` → `Window`.
- `portal_error(ashpd::Error)`: `Cancelled` → `PermissionDenied`; `PortalNotFound` → `Unsupported` (no ScreenCast portal); `Zbus` → `Unsupported` (D-Bus session bus unreachable); else `Backend`.
- `runtime()`: single-threaded tokio runtime with all drivers; error → `Backend`.
- `portal_status()` (pub): ScreenCast portal version and announced source types (monitors / windows), without opening a session or asking permission; `Unsupported` if it does not answer within `PROBE_TIMEOUT`.
- `shared_area(source, position, size, mapping_id)`: what the user chose according to the portal stream. Window with size → `Window {w,h}` (negative → 0); window without size → `Unknown`; position → `Monitor {x,y,mapping_id}`; no position but `mapping_id` → `Monitor {0,0,mapping_id}` (the EI region is matched by the identifier; position only used if the id does not appear); else `Unknown`. A window's position is never used for the pointer.
- `picked_target(area, size)`: target shown for the portal choice (Wayland gives no names, only size): window → `Window{title:"W × H"}`; size → `Monitor{name:"W × H"}`; else monitor with empty name.

## pipewire::restore

- `PortalFailure`: why the `ScreenCast` session did not open, depending on whether the user already saw a dialog. `Dialog`: user closed the dialog or nobody answered in time (asking again would be a second dialog). `Portal`: the portal failed on its own (no portal, invalid session, socket not opened).
- `worth_asking_again`: only `Portal(Backend(_))` (an expired or otherwise revoked token); not after the user answered the dialog nor without a portal.
- `open_restoring(token, open)`: opens with the saved restore token and, if the portal could not restore it without the user having seen a dialog, once more without token: the dialog appears at most once per start. Returns the result and whether the saved token was rejected (must be forgotten even if the retry also fails). Logs a warning when retrying.

## pipewire::screencast

- `cursor_mode(proxy)`: `Metadata` if the portal lists it in `available_cursor_modes` within `PORTAL_TIMEOUT`, else `Hidden`.
- `open_screencast`: `SelectSources` (cursor mode, sources, single selection; `persist_mode = ExplicitlyRevoked` and the restore token only from interface version 4) then `Start`; no stream → `PermissionDenied`. Returns node id, new restore token, `SharedArea` and logical size.
- `screencast_with_timeout`: the session is created outside the dialog deadline so it can be closed. Runs `open_screencast` under `DIALOG_TIMEOUT` and opens the PipeWire socket under `PORTAL_TIMEOUT`. On any failure or timeout the portal session is **closed** before returning, so the portal withdraws the dialog and pending request and a late answer does not reach a dead object. `PermissionDenied` (picker closed or nothing chosen) and dialog timeout → `PortalFailure::Dialog`; everything else → `Portal`.
- `pick(kind)` (pub): opens the portal picker before the room opens and returns the choice (`PickedShare`) with its restore token. The session is closed immediately; at start the capture repeats the choice with the token (the portal does not ask again if it can restore). Requires ScreenCast version ≥ 4, otherwise `Unsupported` (the choice is made when streaming starts).
- `portal_timeout()`: the `Backend` error for a portal that did not answer within `PORTAL_TIMEOUT`.

## pipewire::input

- `EisSender`: channel delivering the EI socket (or the reason there is none) to input injection.
- `InputSession`: the input `RemoteDesktop` session, alive while capturing.
- `remote_desktop_error`: user refused remote control; no RemoteDesktop portal; portal version too old for libei (needs xdg-desktop-portal 1.17+); other.
- `open_input(token)`: keyboard+pointer-only `RemoteDesktop` session after the ScreenCast one. Separate because with the screen sources in the same session KDE's dialog only asks permission and streams every monitor, never allowing one monitor or a window. Persistence and token go in `SelectDevices` from version 2. Returns session, EIS fd, new token.
- `connect_input(eis, token, area)`: `open_input` under `DIALOG_TIMEOUT`; sends `EisSocket {fd, area}` or the error reason; on failure logs a warning and screen sharing continues alone.

## pipewire::session

- `PortalStream`: what the portal returns at start: PipeWire fd, node id, restore token, the `RemoteDesktop` input token, and whether the passed restore token failed and the user was asked without it.
- `PortalFailed`: why the portal session did not start and whether the restore token was rejected before (forget it even if the tokenless attempt failed too).
- `spawn_portal(restore, input_token, eis, sources)`: opens the portal session on its own `portal` thread and keeps it alive until `stop`. With `eis`, then opens the input `RemoteDesktop` session and the EI socket goes out through it. With a restore token, tries restoring and asks once without it if the portal cannot (`open_restoring`). On failure the EI channel gets "the capture did not open: …". On stop closes the input session, then the ScreenCast session. Returns the stream, the stop sender and the join handle; thread creation or a silent thread exit → `Backend`.

## pipewire::diag

- `StreamDiag`: what is known about the PipeWire stream from outside its thread: last state, negotiated format, buffers added, frames delivered, whether it ever reached `Streaming`. Explains a capture that starts and delivers nothing (`FIRST_FRAME_TIMEOUT`). Mutex poisoning is ignored.
- `summary()`: "stream state: …; negotiated format: …; buffers added: N" with explanatory placeholders when the compositor never connected the node / never answered the format.
- `describe_format(info, dmabuf)`: e.g. `BGRx 1920×1080, DMA-BUF (modifier 0x…)` or `…, shared memory`.
- `data_type_name(kind)`: `MemPtr`, `MemFd`, `DmaBuf`, `other`.

## pipewire::buffer

- `BufferPtr {raw, id}`: pointer to a `pw_buffer` taken from the stream, to be returned through the channel, with the id `add_buffer` stored in `user_data`.
- `LiveBuffers`: live stream buffers, `pw_buffer` address → id. When the format renegotiates (resizing the shared window) PipeWire removes and frees every buffer, including those still held or in flight on the `release` channel; returning one of those with `pw_stream_queue_buffer` is a use-after-free (SIGSEGV). The main loop only returns buffers still present with the same id (addresses can be reused). Only touched from the main loop (`add_buffer`, `remove_buffer`, the `release` channel).
- `BufferRelease`: returns a retained DMA-BUF buffer to the compositor when dropped (through the PipeWire loop). If the PipeWire thread already ended, the stream and its buffers no longer exist (send error ignored).
- `Dequeued`: buffer taken with `dequeue_raw_buffer`; goes back to PipeWire (via the channel, so `pw_stream_queue_buffer` is always called from the main loop) when dropped unless retained. `next` (next buffer if any), `datas` (planes), `pts` (compositor presentation timestamp `spa_meta_header.pts`, monotonic ns, if > 0), `cursor` (cursor metadata if present), `retain` (keeps the buffer; returns the `BufferRelease`).

## pipewire::cursor

- `bitmap_channels(format)`: positions of R, G, B (and A, `None` = opaque) in a 4-byte pixel for cursor bitmap formats RGBA, BGRA, ARGB, ABGR, RGBx, BGRx; other formats → `None`.
- `cursor_shape_from(hotspot, bitmap)`: cursor shape from the metadata bitmap.
- `shape_from_pixels(size, stride, data, channels, hotspot)`: shape from a bitmap of `size` 4-byte pixels with `stride`-byte rows; clipped to `CURSOR_MAX_SIDE`; hotspot clamped inside; `None` when empty, stride too short or invalid. Its id comes from the content: same image → same id, different → different.
- `shape_id_of`: hash of size, hotspot and RGBA, never 0 (`| 1`).
- `cursor_state(position, hidden, shape_id, at)`: `position` is the cursor position if the compositor says it is inside the shared area (meta `id` ≠ 0), `None` otherwise. Outside, or with the shape hidden, it is sent as not visible at its last known position (`at`, updated). `None` while the position is still unknown.
- `track_cursor(state, meta)`: per buffer. The bitmap only arrives when the shape changes. The shape is identified by its content: KWin always sets `id` 1 for whatever shape it has, so with its `id` the guest kept the first shape forever (transparent, if the game had the cursor hidden when sharing). Empty or transparent shape → cursor hidden until the next shape. Publishes a `CursorUpdate` to the mailbox and returns the `CursorState`.

## pipewire::pixels

- `is_half_float(format)`: negotiated format is floating-point HDR `RGBA_F16`.
- `copy_half_float(src, w, h, stride)`: copies a `RGBA_F16` buffer to compact rows of `w × 8` bytes.
- `channel_order(format)`: `Some(false)` already B,G,R,X (BGRx/BGRA); `Some(true)` R,G,B,X (RGBx/RGBA) and R/B must be swapped; else `None`.
- `copy_frame(src, w, h, stride, swap_rb)`: copies to compact BGRA in a buffer from the process pool (`crate::pool`): no new allocation per frame. `None` if stride or length are too short.
- `instant_from_monotonic(pts, now)`: the `Instant` matching `pts` (ns of `CLOCK_MONOTONIC`, the compositor stamp), computed with the current monotonic time: `now - (mono_now - pts)`. `None` if `pts` is in the future or older than `MAX_PTS_AGE` (another clock or a late buffer).
- `drm_fourcc(format)`: DRM fourcc of a 32-bit SPA format. SPA names give the memory order; DRM names the order of a little-endian integer: BGRx → XR24 `0x34325258`, BGRA → AR24 `0x34325241`, RGBx → XB24 `0x34324258`, RGBA → AB24 `0x34324241`.

## pipewire::format

- `ModifierOffer`: DRM modifiers carried by an `EnumFormat`: `None` (no modifier property: shared memory), `Choice(list)` (the list the encoder imports, mandatory and unfixated: first round), `Fixed(m)` (already fixated: second round, after the compositor chose).
- `video_format(formats, modifiers, fps)`: `EnumFormat` object of raw video with `formats` (first = default) and the DRM modifiers. Size range 1×1–8192×8192 (default 1920×1080). `framerate` range 0–1000 with default `fps` (clamped 1–1000). `DONT_FIXATE` (PipeWire ≥ 0.3.33) is passed by value because `libspa` only names the constant with feature `v0_3_33`. With variable rate (`framerate` 0/1, what mutter and KWin give) `maxFramerate` rules, and the compositor applies it as minimum interval between frames: asked equal to `fps` it rounds to a multiple of the refresh (60 on a 170 Hz monitor gave 56.7). So it is asked generously (`delivery_cap`) and `FramePacer` picks the cadence by timestamp.
- `delivery_cap(fps)`: max rate asked of the compositor: 4 × fps, at least 240, at most 1000, so it does not round the cadence to the monitor refresh; surplus frames are dropped on arrival (`process`).

## pipewire::params

- `serialize(Value)`: pod bytes; error → `Backend("PipeWire parameters: …")`.
- `format_params(modifiers, options)`: `EnumFormat` params in order of preference: with HDR, `RGBA_F16` in shared memory; DMA-BUF BGRx/BGRA with `modifiers` (if given, non-empty and no HDR); shared memory in the four 32-bit formats. Called with `None` for the in-flight switch to CPU memory (no format carries a modifier).
- `shm_format(fps)`: shared-memory fallback `EnumFormat`: BGRx, BGRA, RGBx, RGBA without modifier.
- `fixated_params(format, modifier, options)`: second DMA-BUF round: `format` with `modifier` fixed and, behind it, the shared-memory fallback (if the compositor cannot allocate with that modifier it falls back instead of leaving the stream without buffers).
- `cursor_meta_size(side)`: `spa_meta_cursor + spa_meta_bitmap + side² × 4` bytes (saturating to `i32::MAX`).
- `buffer_params(dmabuf)`: after negotiating the format: `Buffers` (DMA-BUF or `MemPtr|MemFd`, 4–16, default 6), cursor `Meta` (size range from 1 px to `CURSOR_MAX_SIDE`, default `CURSOR_BITMAP_SIDE`) and header `Meta` (`spa_meta_header`: the compositor presentation timestamp).
- `has_modifier(param)`: the negotiated format has the modifier property (DMA-BUF buffers).

## pipewire::negotiate

- `Negotiation`: what to do after a format `param_changed`: `Fixate{modifier}` (compositor answered with unfixated modifiers: re-announce with this one, picked from its proposals); `Ready{dmabuf}` (format fixated: request buffers, DMA-BUF if it has a modifier); `Shm` (compositor only proposes or fixed modifiers the encoder does not import, or its answer was unreadable: re-announce shared memory only).
- `negotiate(format, offered)`: reads the modifier property of the compositor's `Format` object. With an unfixated list, picks the compositor's preferred (its default) if offered, else the first of its list we offered; none common (a tiling neither the encoder imports nor the CPU can read) → `Shm` instead of frames that would fail one by one. A fixed modifier we did not offer → `Shm`. No modifier → `Ready{dmabuf:false}`. A modifier of another pod type → `Shm`.
- `format_changed` (the `param_changed` callback): ignores non-`Format` params; unreadable format → mailbox fails "PipeWire negotiated an unreadable format"; format neither 8-bit BGR/RGB nor `RGBA_F16` → `Unsupported`. The deserialized object says whether the modifier is fixed or a list; if it cannot be read nothing is guessed: shared memory (without modifier there is no fixation round that could be left half-done). When CPU memory was requested while running (`mailbox.shm_only()`), no modifier counts as offered. Then applies the step with `update_params`, logs it, updates `StreamDiag` format; any error fails the mailbox.

## pipewire::state

- `StreamState`: inside the PipeWire thread: negotiated format, whether buffers are DMA-BUF, modifiers offered (those the encoder imports), options, diagnostics, next frame id, mailbox, last cursor shape, whether the cursor is hidden (last shape empty/transparent — a game hiding it — or the compositor said it is outside the shared area, `id` 0), last known cursor position (meta with `id` 0 does not carry it), `release` channel for retained DMA-BUF buffers, live buffers, next buffer id (never 0), `FramePacer` choosing which compositor frames to deliver for the requested cadence, whether timestamps come from the compositor (decided on the first frame) or arrival since `epoch`.
- `state_changed`: logs, records the state; `Streaming` sets the flag; `Error` → mailbox fails with the message; `Unconnected` → `TargetLost`.
- `add_buffer`: counts, assigns the next id into `user_data`, registers it in `LiveBuffers`, logs the memory type of the first plane.
- `remove_buffer`: removes from `LiveBuffers`, decrements the counter (saturating), logs.

## pipewire::process

- `process` (the `process` callback, on PipeWire's real-time data thread): dequeues the buffer, tracks the cursor, then delivers the image (retained DMA-BUF or copy to BGRA / `RGBA_F16`). Buffers with no image (size 0: only the cursor moved) or `CORRUPTED` are counted as empty. Requested cadence: surplus frames go back to the compositor without copying. Only buffers with an image count: a cursor-only buffer used to take the cadence slot and the game frame right behind it was dropped (moving the mouse at 120 fps requested gave about 30, none when only the cursor moved). The same timestamps are always used (compositor or arrival) so clocks are not mixed. The `Captured` timestamp is the compositor's (when it composed the frame) if present and on the monotonic clock; otherwise arrival in this callback. A cadence changed while running picks other frames among those arriving (not above what was negotiated at start). Logs the first frame.
- `dmabuf_pixels`: fourcc, `dup`ed planes, retains the buffer (`Release`); 0 CPU copies.
- `shm_pixels`: maps the plane's shared memory (stride defaults to width × 4 or × 8), copies; 1 CPU copy.
- `dmabuf_planes(datas)`: duplicates the plane descriptors of a DMA-BUF buffer; `None` if any plane is not DMA-BUF or has an invalid fd.

## pipewire::stream

- `run_stream((fd, node_id), (gpu, options), mailbox, diag, (quit, renegotiate), ready)`: body of the `pipewire` thread: connects the `Stream` (`Video` / `Capture` / `Screen`) to the node and runs the loop until `quit`. Flags `AUTOCONNECT | MAP_BUFFERS | RT_PROCESS`: `process` runs on PipeWire's data thread, which already has real-time priority, so the frame does not wait for this thread to wake. Buffers always return to the stream from the main loop (`release` channel): on the data thread they are only dequeued, and `pw_stream`'s returned-buffer queue is single-producer. The `release` receiver is declared after `stream`, so it is dropped first (reverse declaration order): no buffer reaches a destroyed stream; the lock on `LiveBuffers` is held until the buffer is queued, so `remove_buffer` cannot remove it between the check and `pw_stream_queue_buffer`; a buffer removed by renegotiation is dropped. The `renegotiate` receiver switches to CPU memory in flight: re-announces only modifier-less formats and the compositor renegotiates (drops DMA-BUFs and gives shared-memory buffers). When the compositor stops sharing (window closed or monitor unplugged) the portal node disappears and the stream only goes to `Paused`, with no error: it is watched in the registry (`global_remove` of the node → `TargetLost`). Setup errors fail the mailbox and are sent to `ready`.
- `pods(params)`: serialized params as `&Pod`; invalid → `Backend("invalid PipeWire parameter")`.
- `update_params_raw(stream, params)`: `pw_stream_update_params` with already-serialized params, from the stream's main loop (outside its callbacks, where `Stream::update_params` is not available); negative result → `Backend`.

## pipewire::running

- `Running`: live parts of a running capture: quit and renegotiate senders (renegotiate after `Mailbox::request_shm`), stream thread, portal stop and thread, mailbox, diagnostics, start instant (watched until the first frame), whether a frame was delivered, whether the quiet-source notice was logged.
- `first_frame_watchdog()`: after `FIRST_FRAME_TIMEOUT` without any frame: if the stream never streamed or has no buffers, the explaining error (also left in the mailbox for later calls); with the stream running and buffers, only a one-time notice (the source does not repaint).

## pipewire::capturer

- `PipeWireCapturer` (pub, `Default`, `Send`): capturer through the `ScreenCast` portal and PipeWire.
  - `new()`: asks permission with the portal picker.
  - `with_restore_token(token)`: tries to restore a previous selection without asking.
  - `share_remote_desktop()`: the next capture also opens the input `RemoteDesktop` session and delivers the libei socket through the returned `RemoteDesktopShare`.
  - `with_kind(kind)`: what the portal dialog offers: monitors (`Screen`) or windows (`App`).
  - `restoring(token)`: repeats the `pick` choice with its token (without token the portal asks).
  - `restoring_input(token)`: the RemoteDesktop restore token to use for input (from `allow_remote_control`), so the input dialog is not asked again.
  - `reporting_token(sink)`: whom to notify at start that the portal gave a new token or rejected the passed one (`RestoreTokenSink`), keeping the stored token current across runs.
  - `restore_token()`: token the portal returned to restore this selection next time.
  - `adopt_token(rejected, fresh)`: forgets a rejected token and adopts the new one, notifying the sink only of changes.
  - `Drop` stops the capture.
- `zero_copy_disabled()`: `COROOM_ZERO_COPY=0` (or `off`, `no`, `false`, case-insensitive, trimmed) disables DMA-BUF capture.

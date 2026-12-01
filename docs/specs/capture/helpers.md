# coroom-capture: Tests, counters, idle, pool, pacer, mailbox, synthetic

## Tests

- `crates/capture/src/pipewire/tests/*.rs` (private items): area, capturer (token sink, gpu frames), cursor (shapes by image, hidden shapes, cursor state, metadata size), diag (summary, monotonic dating), negotiate (two-round DMA-BUF), params (BGRA copy, serialization, delivery cap, mandatory unfixated modifiers, shm-only), restore (restore token retry rules).
- `crates/capture/tests/pipewire_portal.rs` (public API): capturer is `Send` and offers the portal target; real capture through the portal, `#[ignore]`d, run with `COROOM_REAL_CAPTURE=1 cargo test -p coroom-capture -- --ignored`.

## counters

Process-wide count of what the capture source delivers, before pacing. Purpose: from the log of a real session,
tell whether missing frames never came from the compositor, were dropped by the requested cadence, or came
without a new image. Cumulative atomic counters (like those in `coroom_session::stats`): the backends' callbacks
bump them and the host's stats line subtracts the previous snapshot. Re-exported at the crate root.

| Item | Meaning |
|---|---|
| `SourceCounters { arrived, empty, paced_out, repeated }` | Snapshot of the cumulative counters. |
| `arrived` | Frames with an image delivered by the source (before pacing). |
| `empty` | Buffers without an image: cursor only (PipeWire) or corrupt. |
| `paced_out` | Frames in excess of the requested cadence. |
| `repeated` | Frames equal to the previous one (WGC CPU path: window not redrawn, cursor moved). With GPU images pixels are not inspected and these are not counted. |
| `SourceCounters::since(before)` | Difference `self - before`, per field, saturating (never underflows). |
| `source_counters()` | Current cumulative counters of this process. |
| `record_arrived/empty/paced_out/repeated()` (crate) | Increment one counter (relaxed); `dead_code` allowed because each backend uses only its own. |

## idle

A source that shares nothing: the one of a voice-and-chat-only room, or the one left after "Stop sharing". It
delivers no frames; the session recognises it (`Capturer::shares_nothing`), tells guests nobody is sharing and
forgets the last frame so it is never sent again (a requested intra frame does not repeat the screen that is no
longer shared).

- `IdleCapturer` (`Default`), `IdleCapturer::new()`.
- `targets()`: one `CaptureTarget::Monitor { id: 0, name: "Nothing" }`.
- `start`: no-op, `Ok`. `stop`: no-op.
- `next_frame()`: `Err(CaptureError::Unsupported("nothing is shared: there are no frames"))`.
- `next_frame_timeout(t)`: sleeps `t` (waits, does not spin) and returns `Ok(None)`.
- `shares_nothing()`: `true`.

## pool

CPU image buffers reused between frames. Copying a frame to CPU memory (PipeWire without DMA-BUF, the WGC staging
texture, the synthetic source) used to allocate and free several megabytes per frame on the backend thread
(`VirtualAlloc` with its page faults on Windows, `calloc` with its zero fill on Linux). The pool keeps up to
`POOL_CAPACITY` buffers: the backend takes one (`take`) and whoever finishes with the frame (the session's
`encode` thread, or the mailbox when it evicts one) returns it (`give` or `recycle_frame`). It is process-wide:
all captures have the size of the screen they share, and those that do not are not returned (the pool keeps the
largest ones). Mutex poisoning is ignored (the inner value is used).

- `POOL_CAPACITY = 3`: one being copied, one in the mailbox, one being encoded by the session.
- `take(len) -> Vec<u8>`: exactly `len` bytes; a stored buffer with enough capacity if any (keeping the previous
  frame's content, which the backend overwrites entirely), otherwise a new zeroed one.
- `give(buffer)`: returns a buffer for reuse; zero-capacity buffers are ignored. When full, the smallest held
  buffer is replaced only if the new one is larger; otherwise the new one is dropped.
- `recycle_frame(frame)`: gives back the buffer of a CPU frame (`Bgra` or `Rgba16F`) no longer in use.
- `free_count()`: number of buffers currently stored.

## pacer

Frame selection for a fixed cadence from a faster source (crate-private).

The source (WGC at the monitor rate) delivers every refresh with its timestamp; the selector keeps the first one
arriving in each slot of the requested cadence. A minimum interval between deliveries (`MinUpdateInterval`) does
not work for this: it rounds up to a multiple of the refresh (60 fps requested on a 144 Hz monitor gave 48, one
frame every three refreshes). With the timestamp and a cadence that advances on its own (not from the last frame),
gaps of two and three refreshes alternate and the average is the requested cadence.

A frame is accepted even if it arrives before its slot when the advance is less than half the source's typical
(measured) interval, capped at half a period: the previous refresh of a faster source (arriving a whole interval
early) never gets in, and a same-rate source whose stamps jitter by several milliseconds (KWin with shared-memory
capture) loses none. A fixed margin of 1/8 period (2.08 ms at 60 fps) dropped up to 7 of every 60.

- `FramePacer::new(fps)`: period `1 s / max(fps, 1)`. State: `next` (ideal time of the next frame, in the
  timestamp scale), `last` (stamp of the last offered frame, accepted or not), `interval` (moving average of the
  source's typical interval, once measured).
- `tolerance()`: half the measured interval, clamped to `[period/8, period/2]`; `period/8` before any measurement
  (safe for 240 Hz feeding 60 fps).
- `measure(at)`: folds the gap since the previous frame into the moving average (weight 1/8 per sample); zero
  gaps and pauses (over 4 periods: static screen) are ignored.
- `accept(at) -> bool`: whether to deliver the frame stamped `at` (increasing, any origin). First frame always
  accepted. Rejected if `at + tolerance < next`. Otherwise the cadence advances from the ideal time; if the source
  stalled (static screen) or fell behind by more than a period, it restarts from this frame.

Test expectations: 60 fps from 120/144/165/240 Hz gives 598..=601 frames in 10 s; 30/60/120 fps from
144/165/170/240 Hz within ±2 of the target with 300 µs alternating jitter; same-rate 60 Hz with ±0.8 ms jitter
loses nothing; ±2..4 ms random jitter at 60 Hz keeps ≥598/600 (≥597 at 59.94 Hz with ±3 ms); 61/64/65/75 Hz give
60 fps (a real host gave 49-50 fps at 64-65 Hz before); a slower source passes through; after a pause the cadence
restarts.

## mailbox

Single-slot mailbox between a backend thread and `Capturer::next_frame`: if a frame arrives before the previous
one is collected, the newest wins (crate-private). Mutex poisoning is ignored.

- `max_fps: AtomicU32`: new cadence for the running capture (0 = none pending); the backend thread collects it
  with `take_max_fps` and rebuilds its frame pacer.
- `shm_only: AtomicBool`: the running capture must switch to CPU memory (`Capturer::set_gpu_frames` with
  `GpuFrames::Off`) because the negotiated encoder does not import its GPU images. The backend renegotiates the
  format and meanwhile accepts no GPU offer.
- `set_max_fps(fps)`: stores `max(fps, 1)` (`Capturer::set_options` while running). `take_max_fps()`: takes it
  once (`None` if none pending); the latest stored wins.
- `request_shm()` / `shm_only()`: request and query CPU memory; not consumed, it holds for the whole capture.
- `put(frame)`: stores the frame; an uncollected evicted frame's buffer goes back to the pool. Notifies one waiter.
- `put_cursor(update)` / `take_cursor()`: latest cursor update without an image; taken once. Only used by the
  PipeWire backend (`dead_code` allowed off Linux).
- `fail(error)`: records the first error (sticky) and wakes all waiters.
- `take(timeout)`: returns a pending frame first, then a sticky error (cloned), then `Ok(None)` if a cursor update
  is pending and a timeout was given; otherwise waits (forever with `None`, until the deadline with `Some`, then
  `Ok(None)`).

## synthetic

Synthetic capturer: a pattern with motion across the whole frame at a fixed cadence. It is the source for CI,
for `coroom probe` without a screen and for the future A/B test of encryption. The pattern combines:

- eight horizontal bands with a gradient that scrolls at a different speed in each (the whole frame changes every
  tick, so the encoder really works);
- a white block bouncing off the edges;
- a row of 32 bars at the top left with the bits of the frame counter, white for 1 and black for 0, so the id can
  be read from a capture of the window.

The cursor is not drawn into the image: it follows its own path and travels as metadata, with a small fixed shape
(`cursor_shape`) to test the cursor over the network in CI.

With HDR requested (`Capturer::set_options`) it delivers `FramePixels::Rgba16F` in scRGB: the SDR pattern at the
203-nit reference white and the bouncing block at 1000 nits, to test the HDR path end to end without an HDR
screen.

Everything is drawn by copying precomputed rows, so it is cheap even in debug. The frame is generated shortly
before the tick (with a margin of twice what the previous render took) and delivered on the tick: `captured_at` is
the tick instant.

Public items (paths unchanged, `coroom_capture::synthetic::*`):

| Item | Meaning |
|---|---|
| `TARGET_NAME = "Synthetic"` | Name of the single target (`CaptureTarget::Monitor { id: 0 }`). |
| `HDR_BLOCK_SCRGB = 12.5` | Block luminance in HDR, scRGB (1.0 = 80 nits): 1000 nits. |
| `CURSOR_SHAPE_ID = 1`, `CURSOR_SIDE = 12` | Id and side of the fixed cursor shape. |
| `cursor_shape()` | 12 × 12 arrow, white with a black edge, hotspot at the tip (0, 0, top left); triangle with `x <= y`, edge at `x == 0`, `x == y` or `y == side - 2`; last row transparent except column 0. |
| `fit` | Re-export of `coroom_proto::video::fit`: reduction to a maximum size with the same rule as the encoder and the session (aspect ratio kept, even sides, never enlarged). |
| `SyntheticCapturer::new(w, h, fps)` | Zero values raised to 1 (no division by zero). Native size = constructor size. |
| `width()`, `height()`, `period()` | Delivered size and interval between frames. |
| `render(frame_id) -> (Vec<u8>, CursorState)` | Draws frame `frame_id` in BGRA (buffer from the capture pool, every row overwritten) and returns the cursor position (visible, `CURSOR_SHAPE_ID`). |

Pattern details (`synthetic::pattern`):

- `BANDS = 8`, `PERIOD = 256` (gradient period in pixels), `COUNTER_BITS = 32`.
- Base rows per band: `width + PERIOD` BGRA pixels; pixel `x` is `[tint, 255 - t, t, 255]` with
  `t = x % PERIOD` and `tint = band * 255 / 7`. Row `y` uses band `y * 8 / h`, shifted by
  `(frame_id * (band + 1) * 2) % PERIOD`.
- Block: side `max(h / 6, 1)`, position `bounce(id * 7, w - side)`, `bounce(id * 5, h - side)`.
- Counter bars: width `max(w / 64, 1)`, height `max(h / 16, 1)`, most significant bit first; one black separator
  column between bars.
- Cursor: `bounce(id * 11 + 40, w - 1)`, `bounce(id * 3 + 90, h - 1)`, its own path so it is distinguishable from
  the block.
- `bounce(step, span)`: position going back and forth between 0 and `span`, one unit per step (0 if `span == 0`).

HDR details (`synthetic::hdr`):

- `SDR_WHITE_SCRGB = 203 / 80`: SDR reference white inside HDR (BT.2408, 203 nits) in scRGB.
- `half_bits(f32) -> u16`: positive normal `f32` (or zero) to `f16`, only for the pattern tables; non-positive
  and subnormal results are 0, capped at `0x7bff`.
- `hdr_table()`: 8-bit sRGB → linear scRGB at the reference white, as `f16`.
- `to_hdr`: converts the BGRA pattern to RGBA half float (alpha 1.0) and paints the block at `HDR_BLOCK_SCRGB`.

Capturer behaviour (`synthetic::capture`):

- `start`: first tick one period from now. `stop`: clears the tick.
- `next_frame`: `Err(CaptureError::Backend("capture not started"))` before `start` or after `stop`. Renders just
  before the tick (budget = 2 × last render cost + `RENDER_MARGIN` of 1 ms), not right after delivering the
  previous frame, so drawing does not compete for CPU with encoding the frame that just left. Sleeps until the
  tick and stamps `captured_at = tick`. If late (the consumer took longer than a period), missed ticks are skipped
  and the cadence re-anchors to now so no frame carries a past timestamp. Frames carry the shared
  `Arc<CursorShape>` and `cpu_copies: 0` (the pattern is born in CPU memory, not copied from anywhere).
- `set_options`: with `hdr`, output is half-float scRGB. The cadence becomes `max_fps` (also while running: the
  next frame already follows the new rate) and the size becomes the native one reduced to `max_size` if it does
  not fit (`fit`); without a maximum, the native size. Returns the options unchanged.

Test expectations: 640×360 with max 300×300 gives 300×168; max 1920×1080 does not enlarge; frames are in order,
never before their tick (9 frames after the first span more than 8 periods); every background row changes between
consecutive frames; counter bars decode back to the id; the same cursor shape `Arc` in every frame; HDR block red
channel equals `half_bits(12.5) = 0x4a40`, `half_bits(1.0) = 0x3c00`, SDR white maps to 203/80 (≈ `0x4113`).

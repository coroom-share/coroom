# coroom-codec: mediacodec::decoder, mediacodec::decoder::cell, mediacodec::decoder::wait, mediacodec::decoder::pts, mediacodec::decoder::machine, mediacodec::decoder::decode, mediacodec::android, mediacodec::android::events, mediacodec::android::ops

## mediacodec::decoder

Platform-independent MediaCodec decoder: the state machine (input, output, flush, reconfiguration,
surface change), buffer and timestamp bookkeeping and the output wait. The real MediaCodec calls are behind
`CodecOps` (`android` on Android; a fake codec in tests).

### Latency of `decode`

MediaCodec decodes on its own thread: after queueing the access unit, the image comes out a bit later (as
long as the hardware takes) or, in decoders that hold frames even when configured for low latency, only when
the next input arrives. `decode`:

1. Collects without waiting what already came out (earlier frames that took longer than the wait).
2. Queues the access unit (all slices) with its own increasing timestamp.
3. Waits for the output **of that input** and returns as soon as it comes out (the codec wakes the wait,
   no polling). The deadline (`WaitPolicy`) comes from measurements, never from assumptions about the
   hardware:
   - normal frame: until the next input is expected (median of measured gaps between calls or, before
     having it, the interval of the `CodecSelected` fps); waiting longer gains nothing and delays queueing
     the next one;
   - intra: additionally, how long the last measured intras took to come out (they are larger);
   - decoder seen holding frames until the next input (`PIPELINE_EVIDENCE` times in a row): no wait,
     waiting cannot get it out; waits again as soon as a frame comes out before the next input;
   - no measurement yet (first frame): at most `OUTPUT_WAIT_LIMIT`, not a hardware time but the liveness
     cap for a codec that delivers nothing.
4. If several images came out, returns the newest and releases the others undrawn (like the session's
   "latest wins" channel).

| Constant | Value / meaning |
|---|---|
| `OUTPUT_WAIT_LIMIT` | 250 ms. Cap on waiting for an input buffer or, with no measurement, for output. Liveness limit (a stuck codec does not block the thread forever), not a hardware estimate. Equals the period at which the session re-requests an intra when a frame yields no image (`DECODER_RETRY` in `coroom-session`): a codec that delivers nothing in that time is treated like one without image. |
| `PIPELINE_EVIDENCE` | 3: consecutive frames whose output appears only after queueing the next before assuming the decoder holds frames. |
| `GAP_WINDOW` | 16 gaps between calls for the median. |
| `KEYFRAME_WINDOW` | 8 remembered intra latencies. |
| `PENDING_LIMIT` | 64 pending inputs remembered (a decoder dropping silently does not grow the list). |
| `BUFFER_FLAG_END_OF_STREAM` | 4 (`NdkMediaCodec.h`). |
| `BUFFER_FLAG_DECODE_ONLY` | 32 (Android 14): buffer not to be shown. |

- `OutputEvent`: `Frame { index, pts_us, flags }` (output buffer with its input's timestamp),
  `FormatChanged` (`INFO_OUTPUT_FORMAT_CHANGED`, read `CodecOps::output_format`), `TryAgain`
  (`INFO_TRY_AGAIN_LATER`, nothing within the deadline).
- `QueueError`: `TooLarge { capacity }` (does not fit; the buffer still belongs to the client) or
  `Failed(msg)`.
- `OutputFormat { width, height, crop }` (`AMediaCodec_getOutputFormat`; crop inclusive):
  `visible_size()` = crop if valid (`right − left + 1`), else `width × height`; `None` if not positive.
- `CodecOps`: MediaCodec operations. `&self` ones are called concurrently from decode, presentation and UI
  threads; `&mut self` ones exclusively. `dequeue_input(timeout)`, `queue_input(index, slices, pts_us)`
  (copies the slices back to back), `dequeue_output(timeout)`, `output_format()`, `release_output(index,
  how)`, `set_output(surface)` (`None`: off-screen placeholder), `flush()` (`AMediaCodec_flush`; delivered
  buffers become invalid), `reconfigure(params, surface)` (stop, configure, start).
- `Factory<C>`: creates the component's codec configured with the params on the surface and started.

## mediacodec::decoder::cell

`CodecCell<C>`: the codec shared between the decoder, the frames it delivered and the surface slot.
- `generation` increases with every flush, reconfiguration or close: a buffer delivered before no longer
  belongs to the client (its index may already be another frame) and is not released.
- `surface_error`: error when changing surface from the UI thread; the next `decode` returns it and the
  following `reset` reconfigures.
- `flush`, `reconfigure` (with the slot's current surface under the slot lock: nobody changes it
  meanwhile), `recreate` (closes the old codec first: a surface accepts only one connected producer, then
  creates another), `close`. A missing codec gives "the decoder is closed".
- As `OutputOwner`: stale generation or closed → `Stale`; without an on-screen surface, nothing is drawn on
  the placeholder (`Discard`, reported `Hidden`).
- As `SurfaceUser`: forwards to `set_output`, storing any error.

## mediacodec::decoder::wait

- `Recent`: window of the last N durations (median, max).
- `Phase`: `BeforeQueue` (came out between two calls) or `AfterQueue`.
- `WaitPolicy`: `note_arrival`, `interval()` (measured median or announced), `pipelined()`,
  `output_wait(keyframe, arrival, now)` (rules above), `note_output(pending, phase, own, now)`: records
  intra latency; output that only appears after queueing the next input counts towards
  `PIPELINE_EVIDENCE`; any other output resets it (waiting helps again).

## mediacodec::decoder::pts

- `Pending { pts_us, frame_id, queued_at, keyframe }`: queued input whose image has not come out.
- `PtsBook`: pending inputs in queue order (without B-frames, the output order); `take(pts)` returns the
  matching entry and forgets older ones (the decoder dropped them); bounded by `PENDING_LIMIT`.
- `next_pts(origin, arrival, last)`: microseconds since `origin`, always greater than the previous (some
  decoders reorder the timestamps they receive; with increasing timestamps and no B-frames, output order is
  input order).

## mediacodec::decoder::machine

`MediaCodecDecoder<C>`: decoder over `CodecOps`.
- `open(codec, info, hint, slot, factory)`: creates the codec on the slot's surface (or the placeholder)
  and registers it with the slot. Error: `Backend("could not open <name>: …")`.
- `drain`: collects what comes out within the wait (returns as soon as the own input's image is out); the
  kept image is the newest, replaced ones go back undrawn (directly, the codec lock is already held).
  Decode-only/end-of-stream buffers and unknown timestamps (from before a flush) are discarded.
- `queue` (step 2): a free input buffer, waiting at most the liveness cap if none (collecting output
  meanwhile), then queue. Errors: `Backend("<name> accepts no more data (no free input buffer)")`;
  `TooLarge` → `Backend("the access unit (N bytes) does not fit in the input buffer (M bytes)")`, records
  `max_input` (grown size) and the next `reset` reconfigures with a larger buffer.
- `decode_locked`: steps 1–3 with the codec lock held.

## mediacodec::decoder::decode

`Decoder` impl: backend `MediaCodec`, zero CPU copies.
- `decode`: empty slice list or all-empty data → `Ok(None)`; pending surface error →
  `Backend("could not change the surface: …")` and reconfigure on reset; closed → `Backend("the decoder is
  closed")`. On error a collected image is released undrawn. Returns a GPU `RawFrame` holding a
  `SurfaceFrame` with the visible size (output format, else configured size).
- `reset`: flushes (`AMediaCodec_flush`, drops references without recreating). If the flush fails (codec in
  error) or the configuration must change (larger input buffer, surface that could not be changed), it
  reconfigures; if that fails too, it recreates; if that fails, it closes (the next `decode` says closed and
  the session moves to another decoder).
- `Drop`: closes the cell; frames still alive no longer touch the codec (other generation).

## mediacodec::android

Thin layer over the NDK MediaCodec (`ndk` 0.9, API level 28): implements `CodecOps` and nothing else; the
logic lives in `decoder`, tested off Android. Native backend: `unsafe` allowed in this module only.

The codec runs in **asynchronous mode** (`AMediaCodec_setAsyncNotifyCallback`): the safe API of `ndk` 0.9
does not give the index of the buffers returned by `dequeueInputBuffer` / `dequeueOutputBuffer` (without it
an output buffer cannot be released from another thread), the callbacks do. Callbacks arrive on an internal
NDK thread and only record the event in a queue with its `Condvar`; `dequeue_*` waits on it and returns as
soon as something arrives (no polling).

Without the view surface the codec renders into a placeholder: an off-screen `AImageReader`
(`AImageReader_newWithUsage`, level 26, `PRIVATE` format, `GPU_SAMPLED_IMAGE` usage) that releases whatever it
receives immediately. Needed because MediaCodec does not support having no surface once configured with
one, and keeping a destroyed `SurfaceView`'s surface puts it in error when asked for buffers.
`PLACEHOLDER_IMAGES` = 2: images are released as soon as they arrive, so with two the producer always has
somewhere to write while the previous is released.

- `open(codec, info, hint, slot)`: `MediaCodecDecoder` with a factory creating `NdkCodec` by component name.
- `NdkCodec::create`: `AMediaCodec_createCodecByName` (error "MediaCodec cannot create the component
  <name>"), configure, start.
- `configure`: callbacks first (async mode requires them before `configure`), then
  `AMediaCodec_configure` with the params on the surface or the placeholder (created lazily, at least 2×2).
- Errors: "placeholder AImageReader: …", "placeholder window: …", "no placeholder window".
- `media_format(params)`: `MediaFormat` from `FormatParams`.

## mediacodec::android::events

- `Events { inputs, outputs, format, error }`; `error` (`onAsyncError`) is returned by the next `dequeue_*`.
- `Shared`: events + `Condvar`. `wait_for(timeout, take)` waits at most `timeout` for `take` to produce
  something; `reset()` forgets indices and error (after flush/reconfigure indices are invalid).
- `callbacks(shared)`: input available → push index; output available → `Frame` (timestamps come from
  `next_pts`, never negative; negative becomes 0); format changed → store `OutputFormat` (width, height,
  crop) and push `FormatChanged`; error → "MediaCodec: <error> (<detail>; recoverable: …, transient: …)".

## mediacodec::android::ops

`CodecOps for NdkCodec`:
- `queue_input`: missing buffer → `Failed("AMediaCodec_getInputBuffer(i) returned no buffer")`; too large →
  the index goes back to the front of the queue (still ours, reused for the next input) and `TooLarge`.
- `flush`: flush, forget indices, then `start` again (async mode needs it for input buffers to arrive).
- `reconfigure`: `stop` (may fail on a codec in error; `configure` tells whether it works), configure,
  start.
- `Drop`: `stop` releases the surface before another codec tries to connect to it;
  `AMediaCodec_delete` (the `Drop` of `MediaCodec`) frees the rest.

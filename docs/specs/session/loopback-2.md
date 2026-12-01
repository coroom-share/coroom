# coroom-session: loopback::encode_control, loopback::encode, loopback::encode::support, loopback::decode, loopback::decode::health, loopback::decode_control, loopback::pipeline, loopback::capture, loopback::present

## loopback::encode_control

- `REOPEN_STEP = 0.20`: relative bitrate change below which an encoder without live bitrate
  (`Encoder::live_bitrate`) is not reopened: each reopen is an intra frame.
- `REOPEN_INCREASE_PERIOD = 4 s`: minimum time between two bitrate increases of an encoder without
  live bitrate. Rate control raises 5 % every 100 ms and its output changes every 10 %: applied
  as is, SVT-AV1, VA-API, AMF, Vulkan or OpenH264 reopened (and sent an intra) several times per
  second, and NVENC, which reconfigures with an IDR, sent about ten per second.
- `IDLE_KEYFRAME = 250 ms`: with no capture for this long and an intra requested, the last frame is
  encoded again (still screen: WGC and PipeWire only deliver frames when something changes).
- `EncodeControl` (crate): encoder control from outside the pipeline (remote session).
  `bitrate_kbps` (applied by `encode` when it changes), `active` (no recipients → no encoding, not
  counted as drops), `next` (configured encoder adopted before the next frame; its first frame is
  intra), size listener. `new`, `replace(encoder)`, `set_size_listener(listener)` (called when the
  produced stream size changes: capture size changed or the cap reduces it; the host forwards
  `HostFrameSize`), `output_size_changed`, `take_next`. `fail(why)` / `take_failure()`: with a
  control, an encoder that errors is dropped instead of ending the thread; the reason waits here for
  the host, and frames are only kept until `replace` gives a new one.
- `SizeListener`: `Box<dyn Fn((u32, u32)) + Send + Sync>`.
- `BitrateGate` (crate): decides when the target bitrate is applied. Live bitrate: always. Without:
  decreases of at least `REOPEN_STEP` immediately (otherwise the link congests); increases of at
  least `REOPEN_STEP` at most every `REOPEN_INCREASE_PERIOD`. The first call always applies and
  counts as an increase. `decide(target, live, now) -> Option<u32>`.

## loopback::encode

`encode_loop(encoder, rx, tx, shared, ledger, control)`: the `encode` thread.

- Keeps the last frame to re-encode as intra when one is requested on a still screen (or a window
  that does not redraw: hidden, minimised, a paused game). CPU frames and PipeWire DMA-BUFs are
  kept (they hold one of PipeWire's 4–16 buffers); D3D11 ones are not (WGC has three and capture
  would run out of buffers); for those the encoder repeats from its own copy
  (`Encoder::repeat_last`).
- Tracks the id of the last frame kept or offered to the preview, to keep it again when the
  preview returns it if no other frame arrived meanwhile. The preview is downscaled on its own
  thread (`PreviewWorker`) from the frame just encoded.
- Reserves the next packet with the last compressed size + 25 %.
- Each iteration: reclaim frames returned by the preview; if nothing is shared, the last frame is
  neither kept nor repeated (an intra requested by someone joining later must not show the previous
  screen). Read the newest frame (others count as `Encoded` drops and their buffers are recycled).
  On timeout, if sharing, an intra is pending and `IDLE_KEYFRAME` has passed, repeat the last frame
  (at most one attempt per `IDLE_KEYFRAME`). Zero-size frames are drops. Capture size changes are
  noted in `Shared`.
- Without recipients or without a codec yet (host waiting for guest capabilities) nothing is
  encoded but the image is kept: if the screen is still when someone arrives, it is the one sent.
  A new encoder from negotiation is adopted already configured (first frame intra) and resets the
  bitrate gate.
- A bitrate the encoder rejects (e.g. "Auto without cap" above what its driver allows) does not end
  the session: it keeps the previous one (warning).
- The whole packet is encoded at once into the buffer that travels to `send`.
- `CodecError::GpuImport`: the negotiated encoder (NVENC, software…) cannot import or download the
  capture's GPU images: capture switches to CPU memory live (`set_capture_gpu_frames(Off)`), this
  frame is lost (warned once). Previously the room closed.
- Nothing to repeat: the intra stays requested for the next frame.
- A repeated frame keeps its id: its capture marks are those of the original. A D3D11 image (and
  the capture buffer it holds) is released as soon as it is encoded.
- Marks `Encoded`; without control (local loop) also `Encrypted` with duration 0 (no encryption).
- Back-pressure, not eviction, towards `send`: an encoded frame is the reference of the next and
  dropping it forced an intra (the biggest, right when sending was tight). If `send` cannot keep
  up, `encode` waits; what accumulates is unencoded capture, evicted for free upstream.

## loopback::encode::support

- `can_repeat(raw)`: CPU images and (unix) DMA-BUFs can be kept for repetition.
- `recycle(raw)`: returns a CPU BGRA/RGBA16F buffer to the capture pool (`coroom_capture::pool`):
  the next frame is copied into it without allocating.
- `stash(raw, tap)`: keeps `raw` as the last frame (if repeatable) after offering it to the preview,
  which takes it to its thread when due and returns it later (`PreviewWorker::returned`). What is
  not kept goes back to the pool.
- `note_output_size`: after encoding, if the stream size changed (other capture, or the cap reduces
  it), logs it once and notifies the host listener; if the encoder downscaled on the CPU, records
  the cost (`Counters::record_scale`) and logs it once per size pair (libswscale; the cost goes in
  the host's periodic line).
- `concat_slices`: lays a frame's slices back to back (the `repeat_last` path).

## loopback::decode

`decode_loop(decoder, rx, tx, evict, shared, ledger, control)`: the `decode` thread.

- `FALLBACK_ERRORS = 4`: failures with an intra already delivered (and no image since) after which
  the decoder is abandoned.
- `FALLBACK_STALL = 2 s`: time without an image since the first delivered intra (with at least two)
  after which the decoder is abandoned.
- `DECODER_RETRY = 250 ms`: minimum interval between two intras requested because a frame produced
  no image.
- With `control` (remote session) the decoder format is the one requested; locally, the given
  decoder. A requested codec/format that could not be opened is not retried every frame, only when
  it changes.
- In the remote session ids are consecutive groups: a gap is a lost frame (expired group, dropped
  from the queue or not decrypted). Locally they are not (capture ids, with their own drops before
  encoding).
- After a loss, an error, or opening the decoder, frames are dropped until the next intra:
  decoding against missing references yields garbage without error in AV1 (dav1d and hardware
  decoders do not report it) and lingering artefacts in H.264 and HEVC. In the remote session,
  once something was decoded, the wait is measured: the first image after it logs `video decodable
  again after waiting for a keyframe` (info, with the ms since the first frame dropped for it, the
  frames dropped and the frame id), the guest-side length of a stall after a lost group.
- When the host changes resolution live (same codec), some hardware backends keep the image context
  of the old size and present garbage without error: a size change from the decoder reopens it
  (that frame is dropped, an intra is awaited).
- `DecodeControl::restart`/software-only change → reopen. Opening a new decoder resets health,
  requires and requests an intra. If no decoder of the codec opens: renegotiate without it.
- No decoder yet (`CodecSelected` not received): drop and request intra.
- Image: the frame id is the one set by the decoder (the input the image comes from, not the
  current one if the decoder holds a frame, e.g. MediaCodec); the negotiated colour space
  (`CodecSelected`) overrides the image's. Marks `Decoded`.
- No image for a non-intra frame: the decoder silently lost references; request an intra (no more
  often than `DECODER_RETRY`).
- Error: corrupt frame or missing references: drop, count decode error, reset, request intra.
- Fallback: a decoder that produces no image from the intras it receives (`DecodeHealth`) is
  excluded and the next in order is opened; if none of that codec is left, the thread asks to
  renegotiate and the guest re-announces capabilities without it, so the host picks another codec
  (usually H.264). A stream that was not announced says nothing about the decoder: nothing is
  excluded, capabilities are only announced again.
- Ledger video label: `{codec} · decoded by {decoder}[ · {format}]` (non-default format only).

## loopback::decode::health

`DecodeHealth`: counts intras given with no image and errors since the first of them. Errors before
an intra do not count (normal loss: references missing until the requested intra arrives).
`broken(now)`: `errors >= FALLBACK_ERRORS` or (`keyframes >= 2` and `FALLBACK_STALL` since the
first). `resized(last, image)`: whether the image has another size than the last decoded (the first
does not count).

## loopback::decode_control

`DecodeControl` (crate): decoder control from outside the pipeline (remote-session guest): the
codec announced by the host; `decode` opens that codec's decoder with the best of `set` before the
next frame (and reopens it if it changes). See fallback in `loopback::decode`.

| Field | Meaning |
|---|---|
| `set` | all probed decoders |
| `accept` | what the guest accepts besides SDR 4:2:0: `(4:4:4, HDR10)` |
| `can_host` | whether the guest can become host (announced with what it decodes) |
| `excluded` | decoders that failed this session |
| `renegotiate` | guest must announce capabilities again |
| `opener` | `DecoderOpener`: opens a decoder of a codec/format from what is left of a `DecoderSet` (tests use fake decoders) |
| `software_only` | software decoders only (guest settings, live) |
| `reopen` | decoder must be reopened (software-only changed or host started another stream) |

- `set_software_only(on)`: on change, reopen and renegotiate with what is left.
- `restart()`: the host reopened its encoder (another `CodecSelected` of the same codec after a
  change of fps, size or backend): the stream restarts with another sequence header and the decoder
  is reopened too. Some hardware decoders do not accept a new header of the same size live: no
  error, no image, frozen video even with intras.
- `take_pending()`: forget reopen/renegotiate requests (at start). `take_reopen()`.
- `accepting(yuv444, hdr)`, `hosting(can_host)`, `with_opener` (test only) builders.
- `request(codec, format)`, `wanted()`.
- `usable()`: decoders left (without the failed ones): what is opened and announced. Software-only:
  if none is software, all are kept (better than no video).
- `announces(codec, format)`: whether the guest announces decoding it (remaining decoders plus
  accepted formats, `GuestCapabilities::from_decoders`).
- `exclude(codec, backend)`.
- `give_up_codec(codec, announced)`: excludes every decoder of `codec` and asks to renegotiate; if
  nothing would remain, starts again with all (better to retry than no video). Only if the guest
  announced it (`announced`, from `announces` before excluding anything): a codec or format it did
  not announce (a `CodecSelected` not meant for it) says nothing about its decoders; then only
  capabilities are announced again. Previously AV1 stayed excluded for the whole session and the
  room fell back to H.264.
- `take_renegotiation()`.

## loopback::pipeline

`LoopbackPipeline` (pub): local pipeline running.
- `start(capturer, encoder, decoder, sink, ledger, config)`: configures the encoder (config size,
  fps, bitrate, `DEFAULT_SLICES`, wanted format), checks decoder codec equals encoder codec
  (`CodecError::Unsupported("the encoder produces X and the decoder accepts Y")`), sets the ledger
  video label, starts capture on the first available target (`CaptureError::Unsupported("nothing to
  capture")` if none) with GPU frames and options from the config, opens the UDP loopback (stops
  capture on failure) and spawns the six threads. Configuration errors are returned here; later
  ones via `failure`.
- `ledger()`, `is_finished()` (frame limit reached or failed), `wait(timeout) -> bool`,
  `failure()` (first error).
- `stop()`: stops and joins threads in order (capture to presentation) and returns the summary.
  A panicked thread → `PipelineError::Thread("`name` panicked")`. Drop joins too.

## loopback::capture

`capture_loop(capturer, tx, evict, shared, ledger)`: the `capture` thread.
- Source change: the previous capture releases its session (and on Linux its portal) and the new
  one starts with an intra, which with another size reopens the encoder; options and GPU frames
  changed live carry over.
- Applies live option and GPU-frame changes to the running capture.
- `CaptureError::TargetLost` while sharing something: the shared application closed (or the
  monitor was unplugged); the room goes on sharing nothing (`IdleCapturer`), like "Stop sharing",
  instead of ending or leaving guests on the last frame; `source_lost` is set.
- Marks `Captured`, records CPU copies, stores cursor and shape, forwards with latest-wins (drops
  on `Stage::Encoded`). On exit stops the capture and any capture left waiting.

## loopback::present

`present_loop(sink, rx, frames, shared, ledger)`: the `present` thread. Installs the sink's
`CursorSink` while alive (cursor between frames goes straight to it). Takes the newest decoded
frame, attaches cursor and shape, presents; marks `Presented` if shown, otherwise a presentation
drop (hidden window: not a latency). Finishes the pipeline after `frames` presentations.

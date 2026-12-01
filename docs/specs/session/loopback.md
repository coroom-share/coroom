# coroom-session: loopback, loopback::config, loopback::frames, loopback::sink, loopback::shared, loopback::shared::slots, loopback::channels, loopback::transfer

## loopback

The complete video pipeline on one machine: capture → encode → local UDP → reassembly → decode →
present, with one timestamp per stage. The same stage loops and shared state are reused by the
remote session (`crate::remote`).

- Each stage runs on its own named thread (`capture`, `encode`, `send`, `recv`, `decode`,
  `present`) and talks to the next one through a bounded channel of capacity `CHANNEL_CAPACITY`.
- Channel policy is **latest wins**: when a channel is full the oldest item is taken out, recorded
  as a drop in the `LatencyLedger`, and the new one is put in.
- Exception: the `encode → send` channel. An encoded frame is the reference of the next one and is
  never thrown away; `encode` waits (`send_or_stop`, back-pressure) and what gets evicted instead is
  unencoded capture in the previous channel.
- Between `send` and `recv` real datagrams travel over `127.0.0.1` (`coroom_transport::loopback`).
- On the two uncompressed channels (`capture → encode`, `decode → present`) the consumer also
  applies the policy when reading: if several frames are waiting it takes the newest and drops the
  rest, so an encoder at its limit always works on the latest captured frame instead of dragging
  two periods of queue. Not done on compressed channels: skipping a frame breaks references.
- A drop is a frame that does not reach a stage and is recorded on that stage: the
  `capture → encode` channel drops in `Stage::Encoded`, the reassembler in `Stage::Received`, etc.
  Since losing a compressed frame breaks the reference chain, any drop or error from encoding on
  requests an intra frame from the encoder (what NACK/PLI does over the network in the remote
  session).
- Presentation is a `FrameSink`: `session` does not depend on `coroom-render`
  (`docs/development/architecture.md` §5), so the application adapts its `Presenter` to this trait.
- Zero copies: at start the capture is asked for the GPU images the encoder accepts
  (`capture_gpu_frames`); `encode` hands the image over untouched (DMA-BUF or D3D11 texture) and the
  decoder may return a GPU image that goes as is to presentation. Each stage records how many CPU
  copies it made (`LatencyLedger::record_cpu_copies`). The encoder is configured with
  `coroom_codec::DEFAULT_SLICES` slices.

| Constant | Value | Meaning |
|---|---|---|
| `CHANNEL_CAPACITY` (pub) | 2 | capacity of each inter-stage channel |
| `POLL` | 50 ms | how often waiting threads check whether they must stop |
| `CURSOR_SHAPES` | 16 | cursor shapes remembered (oldest forgotten first) |

Crate-visible re-exports used by `remote`: `capture_loop`, `encode_loop`, `decode_loop`,
`present_loop`, `recv_or_stop`, `send_latest`, `spawn_stage`, `Compressed`, `DecodeControl`,
`EncodeControl`, `Shared`.

## loopback::config

`LoopbackConfig` (pub, `Copy`): local pipeline parameters.

| Field | Meaning |
|---|---|
| `width`, `height` | maximum stream size; screen capture brings its own size and the encoder reduces it if it does not fit (`stream_size`) |
| `fps` | target frames per second |
| `bitrate_kbps` | target bitrate in kbit/s |
| `frames` | if set, the pipeline ends by itself after presenting this many frames |
| `yuv444` | ask for 4:4:4 chroma when encoder and decoders allow it |
| `hdr` | ask for HDR10 (10 bit, BT.2020 PQ) when encoder and decoders allow it; capture is asked in HDR. If both are asked, HDR wins |

Default: 1920×1080, 60 fps, 10 000 kbit/s, no frame limit, SDR 4:2:0.

- `format_candidates()`: formats to try, preferred first: HDR10 4:2:0 (if `hdr`), SDR 4:4:4 (if
  `yuv444`), SDR 4:2:0 (always last).
- `wanted_format()`: first of `format_candidates`.
- `stream_size(captured)`: unchanged if it fits in `width × height`, otherwise reduced to fit,
  keeping aspect ratio and even sides (`coroom_transport::proto::video::fit`, the same rule the
  encoder and the synthetic capture apply).
- `capture_options()`: `max_fps = fps`, `hdr`, `max_size = (width, height)` (applied by sources
  that choose their own size, i.e. synthetic; screen capture arrives at source size and the encoder
  reduces it). With HDR, float images.
- `gpu_frames(input)`: GPU images requested from capture for an encoder accepting `input`; only
  with the default format (4:4:4 and HDR are converted on the CPU, so `GpuFrames::Off`).

## loopback::frames

- `DecodedFrame` (pub): what reaches presentation. `frame`: I420 or NV12 with packed planes (NV12 is
  what hardware decoders produce and is passed without conversion); `cursor`: last known host
  cursor (travels separately from video, as in the remote session); `cursor_shape`: its shape if
  already received.
- `video_label(encoder, decoder)` (pub): codec text for summary and overlay, e.g.
  `AV1 · SVT-AV1 → dav1d`; `?` for a missing side; empty if neither is given.
- `capture_gpu_frames(input)` (pub): `GpuInput` → `GpuFrames` to request from capture
  (`None → Off`, `DmaBuf{modifiers} → DmaBuf{modifiers}`, `D3D11 → D3D11`).
- `capture_frames_for(capture, input)` (pub): whether a capture delivering `capture` must switch to
  CPU memory for an encoder accepting `input`: `Some(Off)` when it delivers GPU images and the
  encoder reads none (NVENC or software with DMA-BUF, software with D3D11). With GPU images on both
  sides it is not decided here: the encoder imports or downloads them and, if it cannot, reports
  `CodecError::GpuImport` while encoding and the `encode` thread asks for CPU memory then.
- `to_raw_frame(frame)` (pub): turns a captured frame into encoder input by moving the image (no
  copy). Size is trimmed to even (H.264 and HEVC 4:2:0 need it). DMA-BUF: normally the `Arc` is
  unique and the descriptors are moved; otherwise they are duplicated. The capture's `release`
  (e.g. the PipeWire buffer) travels as the image keepalive. D3D11 textures are wrapped likewise.

## loopback::sink

- `SinkError(String)` (pub): presentation-stage error; `Display` is the inner text.
- `FrameSink` (pub trait, `Send`): last pipeline stage. The `present` thread marks
  `Stage::Presented` right after `present` returns.
  - `present(frame)`: present the frame.
  - `cpu_copies()`: CPU copies made by the last `present` (uploading planes to the GPU counts one;
    importing a GPU image, none). Default 0.
  - `shown()`: whether the last `present` reached the screen; `false` when the window could not show
    it (hidden, minimised or no surface): recorded as a presentation drop instead of a latency.
    Default true.
  - `cursor_sink()`: who wants the host cursor **between** frames; the pipeline passes each new
    position from the thread that receives it, with the shape if known. Default none: the cursor
    goes with the next frame.
- `CursorSink` (pub trait, `Send + Sync`): `cursor_moved(cursor, shape)`; called from the session's
  control thread; must not block (nor wait for the screen).
- `NullSink` (pub): draws nothing; for tests and windowless runs.
- `PipelineError` (pub): error that stopped the pipeline. `Display` prefixes:
  `Capture` → `capture: …`, `Codec` → `codec: …`, `Transport(String)` (local UDP loop) →
  `transport: …`, `Sink` → `presentation: …`, `Thread(String)` (thread could not be created or
  panicked) → `pipeline thread: …`.

## loopback::shared

`Shared` (crate): state shared between the stage threads (also those of the remote session).

| Field | Meaning |
|---|---|
| `stop` | threads must stop |
| `keyframe_requested` | an intra frame is pending |
| `cursor` | last host cursor |
| `cursor_shapes` | last cursor shapes, oldest to newest (max `CURSOR_SHAPES`) |
| `finished` + condvar | pipeline finished |
| `failure` | first error |
| `preview` | capture preview tap, if someone asked for it |
| `counters` | stage counters for the periodic log (`crate::stats`) |
| `next_capturer` | new, already started capture the `capture` thread adopts (live source change) |
| `capture_options` + pending flag | new options for the running capture (fps or max size changed with the room open); the `capture` thread applies them to its capture and to any adopted later |
| `capture_gpu_frames` + pending flag | new GPU-image request for the running capture (`GpuFrames::Off` when the negotiated encoder cannot read what it delivers, `capture_frames_for`); applied to the current and later captures. Once on CPU, the room stays on CPU |
| `captured_size` | size of the last captured frame (noted by `encode`); with the cap, the session knows the stream size before announcing it (`LoopbackConfig::stream_size`) |
| `cursor_sink` | who to notify of the cursor between frames (set by `present` with its sink) |
| `nothing_shared` | the current source shares nothing (`Capturer::shares_nothing`): voice-only room or after "Stop sharing"; the encoder forgets the last frame and does not repeat it |
| `source_lost` | what was shared stopped existing (window closed, monitor unplugged) and capture went on sharing nothing; reported once (`take_source_lost`) |

Methods:
- `stopping()`; `finish(error)`: stop, keep the first error, wake waiters; `is_finished()`;
  `wait(timeout) -> bool` (finished?); `failure()`.
- `request_keyframe()`; `take_keyframe_request()` consumes it.
- `remember_shape(shape) -> bool`: stores a shape, replacing the one with the same id; returns
  whether it was new (identical or same `Arc` → false); evicts oldest beyond `CURSOR_SHAPES`.
- `set_cursor(cursor)`: stores it for the next frame and, if the presentation sink wants it between
  frames, notifies it now with the shape if known. `cursor_shape(id)`.
- `sharing()`: whether the current source shares something (announced by the host with `Sharing`);
  `set_sharing` (test only); `note_source(capturer)`; `take_source_lost()` (once).
- `set_capture_options` (last wins) / `take_capture_options` (once) / `latest_capture_options` (for
  an adopted capture). Same trio for GPU frames.
- `note_captured_size(size) -> bool` (changed?); `captured_size()`.

## loopback::shared::slots

- `CursorSinkSlot`: mutex slot for the presentation sink's `CursorSink`.
- `CapturerSlot` (crate): slot for the capture replacing the current one. `put` stops any capture
  already waiting. On drop, a capture left waiting (the session ended before adopting it) is stopped
  so it releases its session.

## loopback::channels

- `spawn_stage(shared, name, body)`: spawns a named stage thread; a body error finishes the
  pipeline. Spawn failure → `PipelineError::Thread("could not create `name`: …")`, also recorded.
- `send_latest(tx, evict, item, ledger, stage) -> Result<bool, ()>`: puts `item`; if full, takes
  the oldest out, records a drop in `stage` and retries. `Ok(dropped?)`, `Err` if the consumer is
  gone.
- `send_or_stop(tx, item, shared)`: waits for room (polling `POLL`); `Err` if stopping or the
  consumer is gone.
- `recv_or_stop(rx, shared)`: next item; `None` if stopping or the producer ended.
- `recv_latest(rx, shared, ledger, stage)`: like `recv_or_stop` but returns the newest waiting item
  and records the others as drops in `stage`.

## loopback::transfer

- `Compressed` (crate): compressed frame in transit (`frame_id`, `keyframe`, `data`).
- `extend_frame_id(last, low) -> u64` (pub): rebuilds a 64-bit id from the 32 header bits, choosing
  the candidate closest to the last received one (ids grow by one, so the 32-bit wrap is detected).
- `send_loop`: sends each frame over UDP with the low 32 bits of its id; marks `Stage::Sent`.
- `recv_loop`: receives frames; datagram-level losses reported by the receiver are recorded as
  `Stage::Received` drops and request an intra; marks `Received` and `Decrypted` (no decryption in
  the local loop: duration 0); a drop when forwarding to `decode` requests an intra.

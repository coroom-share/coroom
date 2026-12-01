# coroom-session: preview, stats

## preview

Preview of what the host shares. The UI shows a small version of what is being captured. The
`encode` thread offers each frame, once encoded, to `PreviewTap`, which takes it at most once per
`period` (`wants`); the frame (not copied) then goes to the `PreviewWorker` thread, which downscales
the BGRA image to `max_width` pixels wide (block averaging), delivers it as I420 (the encoder's same
conversion) to the callback and returns the frame to the `encode` thread, which keeps it for
repeating if needed. Downscaling 1080p costs 2–4 ms: off the `capture` and `encode` threads it
delays no frame. GPU images (DMA-BUF, D3D11) have no CPU copy to downscale: the callback receives
`None` once so the UI can explain why there is no preview.

Files: `preview.rs` (tap), `preview/worker.rs`, `preview/downscale.rs`, `preview/tests.rs`.

- `PREVIEW_PERIOD = 500 ms`, `PREVIEW_WIDTH = 480` (defaults).
- `PreviewCallback = Box<dyn Fn(Option<RawFrame>) + Send + Sync>`: an I420 image or `None` if
  capture is on the GPU.
- `PreviewTap::new(callback)` (defaults) / `with(period, max_width, callback)` (`max_width` ≥ 2).
- `set_enabled(bool)` / `is_enabled()`: the UI says whether the preview is visible (Share page,
  window not hidden); while not, `wants` asks for nothing, so no frame is downscaled and the UI is
  never woken.
- `period()`, `max_width()`.
- `wants(frame) -> bool`: cheap, runs on the `encode` thread. False when disabled or within the
  period. A GPU frame reports `None` once (until a CPU frame resets it) and returns false; a CPU
  frame returns true if BGRA, and must then go to `render` (on the worker).
- `render(frame)`: downscales a CPU BGRA frame and delivers it as I420; other frames are ignored.
- `PreviewWorker` (crate-private): thread that downscales preview frames off the video path. Gets
  the whole frame (no copy) with its tap, delivers it and returns it via `returned()` so `encode`
  stores it again. Thread created with the first frame (`"preview"`), ends when the worker drops.
  `offer(tap, frame)` returns the frame if the thread is still busy with the previous one (no
  preview this time) or could not be created (then it renders inline and logs a warning).
- `downscale_bgra(data, stride, (w, h), max_width, frame_id) -> Option<RawFrame>`: downscales BGRA
  to at most `max_width` wide (even size, same aspect ratio) by block averaging; `None` if the data
  does not match the size.

## stats

Pipeline counters for the periodic log (`STATS_PERIOD`): one compact line per end with the
frames per second of each stage, encode or decode times, bitrate and intra frames. Logged at
`info`, target `coroom::stats`, to diagnose a real session from the log file. Counters are
cumulative and atomic (each stage's threads touch them); the line writer keeps the previous
snapshot (`StatsWindow`) and subtracts.

Files: `stats.rs` (counters), `stats/window.rs` (`StatsWindow`, `LinkCounters`, host/guest lines),
`stats/window/audio.rs` (audio line), `stats/tests.rs`.

- `STATS_PERIOD = 5 s`. Private `MAX_SAMPLES = 4096` timing samples kept between lines (~8 s at
  480 fps).
- `VideoCounters` (public, from `remote::RemoteSession::video_counters`): `encoded`,
  `forced_keyframes` (intra the encoder made on request), `coalesced_requests` (intra requests
  grouped or ignored because one was already on its way), `received`, `decoded`,
  `keyframe_requests` (sent by the guest, not counting the media receiver's), `decoder_fallbacks`
  (decoders abandoned for producing no image).
- Crate-private `Counters`: captured, encoded, encoded_bytes, sent, received, received_bytes,
  decoded, presented, forced_keyframes, coalesced_requests, keyframe_requests, bitrate_changes,
  decoder_fallbacks, stalled_sends (frames not sent to some guest because its link was stuck), plus
  encode/decode/scale (CPU downscale to the resolution cap, only when capture does not fit) timing
  samples. `bump`, `record_encode`, `record_decode`, `record_scale`, `video()`.
- Crate-private `LinkCounters` (guest media receiver, cumulative): `dropped` groups (deadline),
  `late` objects, `lost_objects`, `nacks`, `keyframe_requests`.
- `StatsWindow::new`, `due()`, and the lines (rates since the previous line; percentiles p50/p95
  over the samples, which are drained):
  - host: `host: capture … fps (source gives …: off cadence …, cursor only …, repeated …), encode
    … fps (p50/p95 ms)[ of which downscaled on CPU N (p50/p95)], send … fps, target N kbit/s,
    actual N kbit/s, forced intra N (coalesced N), bitrate changes N, unsent on stalled link N,
    drops <stage=n,…|0>` (source = `coroom_capture::SourceCounters` before pacing).
  - guest: `guest: receive … fps (N kbit/s), decode … fps (p50/p95), present … fps, groups lost N,
    objects lost N, late N (arrived after their frame was given up) and surplus N (after their
    frame was already whole: trailing repairs, FEC-completed frames), nack N, intra requested N
    (+N from the receiver), decoder changes N, drops …`. A new receiver (reconnection: counters went backwards) restarts from zero.
  - audio: `guest, audio: <track>: receives N, concealed N (FEC N, DRED N), played from copies N,
    late N, empty N, trimmed N, stretched N, longest gap N frames, target N ms, jitter p95 N ms, output starved N
    and overrun N; …`, one part per track with packets; `None` if no audio arrived. A new buffer
    (reconnection: `received` went backwards) restarts from zero.
  - Drop stage ids: capture, enc, encr, send, recv, decr, dec, pres.

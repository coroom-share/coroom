# coroom-audio: platform::ring

## platform::ring

Sample ring between the thread of a native backend (the PipeWire callback, the WASAPI event loop,
the AAudio callback) and the session audio thread. It is reserved when the stream opens: neither
the callback nor the reader allocate afterwards. Also `Pull`, on-demand playback from those same
threads. A poisoned mutex is recovered with `PoisonError::into_inner`: the ring holds plain samples
and counters, which stay valid.

| Item | Value / behaviour |
|---|---|
| `RING_MS` | 500 ms: ring capacity (`samples_per_frame × 50`) |
| `IO_TIMEOUT` | 2 s: the longest playback waits before declaring the stream lost (`DeviceLost`) |
| `SILENCE_AFTER` | 40 ms: without audio for this long, capture delivers one frame of silence (a loopback gives nothing while nothing plays; a suspended device neither) |
| `MAX_CAPTURE_FRAMES` | 3: if capture accumulates more frames, the oldest are dropped (latency does not grow): at most two frames wait behind the one being read |

- `Ring { samples, capacity, last_push, last_chunk, failure, overruns, underruns }`. `last_push`:
  in capture, the instant (local monotonic clock) right after the newest sample, i.e. when the end
  of the last arrival was captured, using the device timestamp if it gave one and the arrival
  otherwise; in playback, when the last frame was queued. `last_chunk`: in capture, the
  interleaved samples of the last arrival (the stream quantum).
- `Shared`: the ring behind a mutex, a condition variable, `delay_us` (playback: device delay to
  the speaker in µs, 0 if unknown) and, in capture, an optional `Arrivals` to notify.
  - `new(format)`: ring of 500 ms of `format`.
  - `lock()`, `counters()`, `failure()`, `fail(err)` (keeps the first error and wakes everyone).
  - `note_underrun()`: the device ran out of audio (WASAPI detects it).
  - `notify_arrivals_to(arrivals)`: capture also notifies `arrivals` of each arrival (set once;
    later calls change nothing).

### Capture

- `push(format, samples, captured_at)`: adds samples that arrived now; if they do not fit the
  oldest are lost (`overruns`). `captured_at` is when the **first** of them was captured according
  to the device (the PipeWire or WASAPI timestamp of that buffer); with `None` the arrival is taken
  as the end of what was captured. Wakes readers and the `Arrivals`.
- `push_gap(format, frames)`: the device reports `frames` lost frames (per channel) right before
  the next arrival (WASAPI `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY`, the gap measured by the device
  position of each packet). Filled with silence, at most the ring capacity, so the queue stays
  contiguous: without it the capture time of what came before the gap would be shifted by the gap.
  It does not change the last arrival time: the packet behind sets it.
- `head_captured_at`: capture time of the oldest queued sample: end of the last arrival minus what
  is queued (the samples of a capture stream are contiguous).
- `has_frame(format)`: a whole frame is waiting and the stream has not failed.
- `read_frame(format, out)`: waits for one frame and leaves it in `out`; silence (and an underrun)
  if nothing arrives within `SILENCE_AFTER`, stamped with the instant of the decision. If more
  than `MAX_CAPTURE_FRAMES` frames are queued, it drops the oldest keeping one frame behind (one
  overrun). The frame carries `head_captured_at`.
- `try_take(format, out) -> Option<Instant>`: capture without waiting: if a frame is there, takes
  it and returns when its first sample was captured. What stays queued behind is at most one frame
  (10 ms) or, if the stream delivers larger quanta, the last arrival; the oldest is dropped, so a
  mix with its own clock (`apps::AppMixSource`) never accumulates a hidden queue.
- `backlog_full(format)`: the queue already holds everything `try_take` leaves behind the frame it
  takes, so the next arrival would start losing audio.

### Playback

- `pop_into(out)`: takes `out.len()` samples for the device (silence if missing, counting an
  underrun once something was ever queued).
- `wait_ready(format)`: waits until at most one frame (of the two allowed) is queued; the stream
  error, or `DeviceLost` after `IO_TIMEOUT`.
- `write_frame(format, samples, latency)`: queues `samples` once at most two frames are queued
  (or the frame itself if larger) and estimates when they will play: now + what was queued + the
  device delay (`delay_us`), or `latency` if the device does not report it. What does not fit in
  the ring is dropped as one overrun.

## Arrivals

Arrival notice shared by several captures: whoever waits for any of them (the per-application
mix, `apps::AppMixSource`) sleeps on it instead of on its own clock.

- `generation()`: arrivals so far; read it before looking at the rings and pass it to `wait`, so
  an arrival in between is not missed.
- `wait(seen, deadline)`: waits until something arrives after `seen`, or at most until `deadline`.

## Pull

On-demand playback: what `Render` produces for each frame and what is left of the last one, when
the device asks for quanta that are not 10 ms.

- `Pull::new(render)`.
- `fill(out, channels, delay)`: fills `out` (interleaved, `channels` channels), asking for a new
  frame whenever the previous one is used up; the first sample of `out` plays within `delay`, and
  each new frame is stamped `now + delay + the duration already written`. A device that asks for
  128 frames gets one 10 ms frame spread over several callbacks.

# coroom-audio: synthetic

## synthetic

Synthetic source and sink, for tests and `--headless` (no audio devices).

## synthetic::tone

`ToneSource`: a continuous sine (no phase jumps between frames) that delivers one frame every
10 ms **in real time** (like a device: the frame is ready 10 ms after its first sample) with the
exact capture stamp of that first sample.

- `new(freq, channels)`: a `freq` Hz tone at −10 dBFS (amplitude 0.3) on 1 or 2 channels, paced.
- `with_amplitude(amplitude)`: peak amplitude (0-1).
- `unpaced()`: without waiting: each `read` returns the next frame immediately (stamps are still
  those of a real-time capture from `start`).
- `frames_read()`, `freq()`.
- `AudioSource`: `start` takes the channels of the config and resets the origin; `read` before
  `start` is `Stopped`; `describe()` is `synthetic tone of {freq} Hz`.

## synthetic::recording

`Recording { channels, samples, writes, underruns }`: what a `CaptureSink` has played: interleaved
samples in order; per write, when it plays and the sample where it starts; times the virtual device
had nothing to play.

- `frame_levels()`: RMS level (dBFS) of each 10 ms frame played.
- `longest_silence(threshold_dbfs, ignore_tail)`: longest run of frames below `threshold_dbfs`
  after the first one above it (not counting the final silence if `ignore_tail`).

## synthetic::sink

`CaptureSink`: a virtual playback device that consumes at real pace with a fixed latency: `write`
blocks while more than `CaptureSink::BUFFER` is queued, returns when the frame will play and keeps
everything played (with those times) in a shared `Recording` for the test to analyse. It is for
tests: the recording grows. At real pace it plays **on demand** by default (`start_pull`, like the
PipeWire output): a thread acts as the device (`synthetic-audio`), asks for each frame when its
10 ms slot starts and hears it the device latency later; with `CaptureSink::pushed`, through the
`write` queue.

- `BUFFER`: 20 ms (two frames): the longest queue before blocking.
- `new(channels)`: 1 or 2 channels, `DEVICE_LATENCY` (10 ms), paced, on demand.
- `pushed()`: no on-demand playback, only the `write` queue (like a sink without `start_pull`).
- `with_latency(latency)`: latency of the virtual device (how long what leaves the queue takes to
  play).
- `unpaced()`: never blocks (consumes at once; times still follow real pace from the first).
- `recording()`: the shared recording (readable while playing).
- `wait_ready()`: there is room when at most `BUFFER` minus one frame is queued. `Stopped` before
  `start`.
- `write(samples)`: if the queue had run dry while paced, counts an underrun; waits while more than
  `BUFFER` is queued; the frame plays when the queue ends plus the latency.
- `supports_pull()`: paced and not `pushed`. `start_pull` otherwise fails with
  `Unsupported("synthetic sink without real-time pace or with a queue")`. The device thread starts
  each slot on time without accumulating sleep delays; if it arrives a whole slot late, the slot
  is an underrun and it counts again from now.
- `check()`: `DeviceLost` if the device thread ended, `Stopped` if not pulling.
- `device_counters()`: the recording underruns, no overruns. `describe()`: `synthetic sink`.

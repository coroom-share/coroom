# coroom-audio: mix, sync

## mix

Mixing of N streams with per-sender gain and a peak limiter.

Each output frame is built with `Mixer::begin`, one `Mixer::add` per stream (mono or stereo; mono
is spread over both channels, stereo is averaged into mono) and `Mixer::finish`. The accumulator
holds `i16` sample units in floating point (exact for integers: a stream at gain 1 comes back
identical) and lives in the mixer: no allocation on the hot path.

**Transparent while it fits**: if the sum does not exceed full scale, `finish` writes it as is,
sample by sample. A single stream at gain 1 (game audio on the host or guest, without voices)
comes out bit-identical whether it came from PipeWire or WASAPI: the mixer never changes the level
or dynamics of anything already valid.

**Limiter only on excess**: if the sum exceeds full scale (several loud sources at once, a gain
above 1), a gain common to every channel (it does not move the stereo image) drops just enough for
the peak to fit. It falls with a ramp of `ATTACK_MS` that starts before the peak inside the frame
itself (the whole frame is in the accumulator before it is written: looking ahead adds no delay)
and returns to 1 with a ramp of `RELEASE_MS`. No hard clipping: no sample stays flat at the limit,
the waveform is only scaled.

| Item | Value / behaviour |
|---|---|
| `ATTACK_MS` | 1: time the limiter takes to bring the gain from 1 to 0 (a 6 dB reduction takes half) |
| `RELEASE_MS` | 100: time to return from 0 to 1 |
| `MAX_SOURCES` | 32: senders with their own gain at most (later ones keep gain 1) |
| `LOOKAHEAD` | samples ahead the limiter looks: its attack (48) |

- `Mixer::new(channels)`: output of 1 or 2 channels (clamped).
- `channels()`, `added()` (streams summed in this frame), `limiter_gain()` (1 when idle).
- `set_gain(source, gain)` / `gain(source)`: linear gain of sender `source` (1 by default; 0 mutes
  it and `add` skips it; negative is 0).
- `set_master(gain)`: overall gain after the sum, before the limiter.
- `begin()`: starts a new frame. `add(source, samples, channels)`: adds a frame of `source`.
- `finish(out)`: writes the mix to `out` (one frame of `channels()` channels): as is if it fits;
  otherwise with the limiter. The envelope is computed in three passes: the gain each instant
  needs so no channel exceeds full scale; ahead, the minimum over the next `LOOKAHEAD` samples
  within the frame (what comes after is not known yet; without this, before each peak the gain
  would follow the waveform sample by sample and flatten it at the limit: clipping under another
  name); backwards, the gain starts falling before each excess at most `ATTACK_STEP` per sample;
  forwards, it returns towards 1 at `RELEASE_STEP` per sample, never above what fits. If the frame
  already starts above what fits, it drops at once on its first sample (there is nothing before to
  ramp): still no clipping.
- `headroom(value)`: largest gain for `value` to fit, 1 if it already does; `to_i16` rounds and
  saturates (the saturation only covers the rounding error of the gain).

## sync

Sync of the game audio with the video.

The guest knows, in its own clock, when each video frame was captured (the host `Captured` stamp
converted with the `Ping`/`Pong` offset) and when it presented it, and the same for each audio
frame (its converted `capture_us` and the estimated time it plays, `Played`). For each audio frame,
`AvSync` looks for the video frame captured closest and computes

`A − V = (plays − captured)_audio − (presented − captured)_video`

(positive: audio is late). With the moving average of those samples it recommends how much extra
delay to give the audio jitter buffer (`AvSync::recommend`, every `RECOMMEND_PERIOD`): if audio is
early, more delay (it stretches); if late, less (it trims, down to the buffer minimum). Video is
never delayed, and audio no more than `DEFAULT_MAX_DELAY` (or `AvSync::set_max_delay`) to match
it: in a game audio on time is worth more than perfect sync. Each recommendation moves the
adjustment at most one frame (10 ms), and only if the offset exceeds half a frame, to avoid
oscillation.

Nothing here allocates or sorts on the hot path: the windows are fixed arrays and the percentiles
(`AvSync::stats`) are computed over a stack copy, outside the device callback (playback asks for
them from its counters thread).

| Item | Value / behaviour |
|---|---|
| `VIDEO_WINDOW` | 256: video frames remembered (about 4 s at 60 fps) |
| `OFFSET_WINDOW` | 512: \|A−V\| samples for the percentiles |
| `MAX_PAIR_DISTANCE` | 100 ms: max distance between audio and video captures to pair them |
| `MAX_ADJUST_MS` | 200: largest recommended adjustment when trimming (advancing audio); when delaying, `DEFAULT_MAX_DELAY` rules |
| `DEFAULT_MAX_DELAY` | 60 ms: the most audio is delayed to match video by default; if video is later, audio does not wait for it |
| `RECOMMEND_PERIOD` | 100 ms: how often to call `recommend` |
| `SMOOTHING` | 0.05: weight of each new sample in the moving average |
| `DEADBAND_US` | half a frame (5 000 µs): offset from which it corrects |

- `AvStats { samples, p50_abs_ms, p95_abs_ms, offset_ms, adjust_ms }`: percentiles of \|A−V\| of
  the window, current signed mean offset (positive = audio late) and recommended extra delay.
- `AvSync::new()` (also `Default`).
- `set_max_delay(max)` / `max_delay()`: the most audio may be delayed for sync (zero: never).
- `set_limits(min_ms, max_ms)`: what the audio buffer can really adjust, in ms (trimming ends at
  its minimum): the recommendation goes no further, nor beyond the maximum delay. `min` is
  clamped to `[-MAX_ADJUST_MS, 0]`, `max` to `[0, max_delay]`.
- `on_video(captured, presented)`: a video frame captured at `captured` (local clock) was presented
  at `presented`.
- `on_audio(captured, played) -> Option<i64>`: an audio frame captured at `captured` plays at
  `played`; returns its A−V in µs if there is a video frame within `MAX_PAIR_DISTANCE` to compare
  with (the nearest capture).
- `offset_ms()`: smoothed offset in ms. `adjust_ms()`: the current recommendation without moving
  it.
- `recommend() -> i32`: recommended extra delay in ms; call every `RECOMMEND_PERIOD`. The caller
  applies it and, since audio latency changes by that amount, the average is corrected with it.
- `stats()`: percentiles of the window; sorts a stack copy (no allocation): call it outside the
  device callback.

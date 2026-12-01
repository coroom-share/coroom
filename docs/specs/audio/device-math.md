# coroom-audio: platform::convert, platform::tuning, pacing

## platform::convert

Conversion between pipeline frames (interleaved `i16` PCM at 48 kHz, one or two channels) and the
format of a device that does not convert for us: the mix format of the WASAPI engine in
low-latency shared mode (`IAudioClient3`), which is 32-bit float with the device channels, or
16/32-bit integers; AAudio when it grants float or other channel counts. Only at 48 kHz: the rate
is never converted here (if the engine mixes at another rate, the WASAPI backend opens the classic
mode with the engine's automatic conversion).

- `Sample` (little-endian): `Int16`; `Int32 { valid_bits }` (signed, the useful bits
  left-aligned: 24 in 32, or 32); `Float32` in `[-1, 1]`. `bytes()`: 2 or 4.
  - Writing: `Int32` puts the 16 useful bits on top whatever `valid_bits` is (the rest zero);
    `Float32` divides by 32 768.
  - Reading: `Int32` takes the high 16 bits; `Float32` multiplies by 32 768, rounds and
    saturates.
- `DeviceFormat { sample, channels }`: `pcm16(channels)` is ours (the conversion is a copy);
  `bytes_per_frame()`.
  - `encode(pcm, channels, out) -> usize`: writes the frames of `pcm` (`channels` of ours) in the
    device format. Same channels: copied. Our stereo to a mono device: the mean. Our mono to
    several channels: the first two (front) channels, the rest silent; our stereo: the first two.
    Returns the bytes written: whole frames that fit in `out`, never more.
  - `decode(bytes, channels, out) -> usize`: reads the whole frames of `bytes` into `out` with
    `channels` of ours. To mono: the mean of every device channel. A mono device to stereo: the
    same sample in both; more channels: the first two. Partial frames are ignored; returns frames
    read.

## platform::tuning

AAudio math that does not depend on the platform, testable without the device.

- `BufferTuner`: size of the buffer of a burst-driven playback stream. Starts at **one burst**
  (the frames the device moves at once, `AAudioStream_getFramesPerBurst`) and grows by one burst
  each time the stream's own xrun counter (`AAudioStream_getXRunCount`) rises, up to the capacity
  the stream reports. It is the low-latency tuning the AAudio guide recommends: no assumed size,
  only what is measured.
  - `new(burst, capacity, current)`: with `burst` 0 (unknown) the step is `current` (at least 1);
    a capacity of 0 does not limit.
  - `size()`: the size to request now (one burst at opening, capped by the capacity).
  - `granted(frames)`: what the stream granted (it may round); 0 is ignored.
  - `observe(xruns) -> Option<usize>`: if the count rose, one more burst (up to the capacity) and
    the new size to request; `None` if unchanged. Several xruns at once still add one burst.
- `time_until_presented(stamp_frame, stamp_ns, frame, now_ns, rate)`: output: how long until frame
  `frame` plays, given that `stamp_frame` played at `stamp_ns` (monotonic clock); what should have
  played already counts as zero. `None` with a rate of 0.
- `time_since_captured(...)`: input: how long ago frame `frame` was captured; a frame "from the
  future" (a stamp ahead of the clock) counts as just captured.
- `capture_backlog(available, frame)`: frames to drop before reading the next frame of `frame`
  frames when the device already has `available` waiting: with more than three frames, the oldest
  down to two (the one read and one behind), like the ring of the other backends. A late reader
  loses old audio instead of accumulating latency.
- `frames_or_error(code)`: the result of `AAudioStream_read`, `AAudioStream_write` and
  `AAudioStream_setBufferSizeInFrames`: frames if not negative, otherwise the AAudio error code.
  `ndk` 0.9 treats any non-zero value as an error (`AudioError::from_result`), so the backend looks
  at the code again here.
- `parse_device_id(name)`: an Android device id (`AudioDeviceInfo.getId()`, always positive)
  written as text, as it comes from `--speaker` or `--mic`; `None` otherwise.

## pacing

How much to write into the buffer of an event-driven playback device (WASAPI shared mode) on each
event.

The engine consumes one **period** of the buffer per pass (from `GetDevicePeriod`: 10 ms almost
always, but 10.16 ms with a 44.1 kHz mix converted to 48 kHz, 512 frames on some drivers, 20 ms on
USB or Bluetooth) and signals an event. Writing "one 10 ms frame per event" leaves the buffer ever
shorter when the period is not exactly 480 frames, and one lost event (or two merged by a late
wake-up) empties it: the engine plays silence in pieces and the audio sounds robotic.

`Pacing` refills on each event up to a **target level** of **one period plus a measured margin**:
on each event it looks at how much the engine took since the previous write (the level left then
minus the padding now, `GetCurrentPadding`), and the margin is the largest excess over one period
in the window of `MARGIN_WINDOW` events (rate conversion that does not always consume the same, a
late wake-up, a lost event). If the engine took everything (it ran dry), the consumption is
estimated from the real time elapsed. No constant says how long the hardware takes: during the
first window the margin is one period (survives a lost event) plus the wobble already seen;
afterwards, only what was observed. It is a pure state machine, tested against a simulated device.

- `MARGIN_WINDOW`: 500 events in which the largest excess over a period is remembered (about 5 s
  with 10 ms periods): an occasional late wake-up stays covered that long, and if it does not
  repeat the margin falls again. The margin is the max of the current and the previous window.
- `hns_to_frames(hns)`: frames (per channel) at 48 kHz of a duration in 100 ns units, rounded up;
  negative is 0.
- `Pacing { buffer, period, target, margin, .. }`: buffer size, engine period, target level and
  measured margin, in frames.
  - `new(buffer, period)`: a `period` of 0 (the device does not say) is one 10 ms frame. The first
    margin is one period; the target is `period + margin`, never above the buffer.
  - `prefill()`: frames of silence written before starting the stream (one period): the engine
    has something to read on its first pass and the first event already fills up to the target.
  - `frames_to_write(padding, elapsed)`: frames to write now with `padding` frames still in the
    buffer, when `elapsed` real-time frames passed since the previous call: what is missing up to
    the target, never more than the free space. Records what the engine took for the margin and
    assumes everything returned is written.

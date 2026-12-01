# coroom-audio: apps

## apps

Per-application audio: which applications play (`playing_apps`) and a source that mixes the chosen
ones (`AppMixSource`), the same on every platform.

Each backend says which streams play, each with the key of its application, and opens one capture
per stream (PipeWire: the playback node of the application; WASAPI: the loopback of its process).

- `RESCAN`: 1 s: how often the playing applications are looked at again.
- `PlayingApp { key, name, streams }`: an application playing audio now. `key` is stable across
  sessions (lower case): the executable name on Windows (`game.exe`), `application.name` (or the
  binary) on PipeWire; it is what is stored to remember a removed application. `name` is for
  display. `streams` (crate-private): the backend identifiers of its playing streams.
  - `PlayingApp::new(key, name, streams)`: normalises the key; an empty or blank name falls back to
    the key.
- `normalize(key)`: lower case, trimmed.

## apps::filter

- `AppFilter`: which applications are sent: `AllExcept(keys)` (every one that plays, now or later,
  except these) or `Only(keys)`.
  - `includes(key)`: whether the application with `key` is sent (keys compared normalised).

## apps::taps

- `Tap { shared, _guard }`: an open capture of one stream: the ring the backend fills and what
  keeps it alive (dropping it makes the backend close it).
- `AppBackend: Send + Sync + 'static`: what each backend contributes to the mix.
  - `playing()`: applications playing now (without coroom).
  - `open(stream, format)`: opens the capture of `stream` in `format`.
  - `label()`: backend name for `AudioSource::describe`.
  - `covering(streams)`: of the streams to capture, the ones to open: on Windows each capture
    includes the child processes, so one already covered by an ancestor is removed (it would play
    twice). Default: all.
- `sync_taps(backend, filter, format, taps, arrivals)`: opens what is missing (wired to the shared
  `Arrivals`) and closes what no longer plays or is no longer sent. If the backend cannot list, it
  logs at debug level and changes nothing. A closed capture is dropped outside the lock: closing a
  stream waits for its thread.
- `pace(taps, lead, format) -> bool`: whether it is time to mix: when the capture setting the pace
  (`lead`) has a frame. Without one (none yet, or it closed) the first capture with a frame sets
  the pace; if the one setting it does not deliver, another whose queue is full takes over, since
  it would otherwise start losing audio.
- `Scanner`: the thread that keeps the captures up to date; dropping it stops and joins it.

## apps::source

`AppMixSource`: mix of the audio of the applications an `AppFilter` selects (crate-private
constructor `new(backend, filter)`; created by `game_source`).

- **Paced by one capture**: the pacing capture is the first that delivered a whole frame; the mix
  waits for its next frame (a notice common to every capture, `Arrivals`), then takes whatever the
  others have without waiting for them (a silent application delivers nothing) and sums with the
  `Mixer`, which passes a lone stream untouched. Each capture has its own phase (WASAPI wakes each
  loopback separately): mixing as soon as any arrived produced one frame per arrival, twice the
  frames with two applications. If the pacing capture stops delivering (its application went
  quiet), the pace moves to another as soon as that one has a full queue, before losing audio. The
  clock is the device's (the PipeWire graph, the WASAPI engine), not one of our own: with our own,
  any drift or phase between the two clocks inserted silent frames or threw audio away.
- While audio arrives it waits for the next frame until `SILENCE_AFTER` after the last one, like a
  single capture (`Shared::read_frame`); without audio it delivers silence every 10 ms on its own
  clock (restarted from now if it fell more than five frames behind). Behind what it takes it
  leaves at most one frame (10 ms) queued per capture, and the frame carries the real capture time
  of what it mixes (the earliest of the mixed captures, given by the device for each buffer; never
  "now minus something"). Silence carries the instant it was decided.
- **Follows the applications**: a thread (`audio-apps`) looks again every `RESCAN` and opens or
  closes captures according to the `AppFilter`. With `AppFilter::AllExcept`, an application that
  starts playing later joins on its own. The first pass runs in `start`: if the backend does not
  answer, `start` says so.
- **Never captures coroom**: the backend drops the streams of this process, so the room voice does
  not come back as echo.
- `set_app_filter(filter)`: changes which applications are sent; the stream thread applies it at
  once (opens the new ones and closes the dropped ones) without stopping the mix. Returns `true`.
- `describe()`: `all applications (backend)`, `all applications except a, b (backend)`,
  `only a, b (backend)` or `only no application (backend)`.
- `stop()` (also on drop): stops the scanner and closes every capture.

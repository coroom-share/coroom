# coroom-audio: follow

Which device events move a stream that plays or records on the system default device. The
decision is pure and tested on every system; the backends only feed it events. The WASAPI backend
uses it; PipeWire needs nothing of it (see below).

- `Flow`: `Output` (playback, and the loopback of the default output) or `Input` (microphone).
- `Role`: `Console`, `Multimedia`, `Communications`, the roles Windows keeps a default for.
  Streams open the `Console` default, so only that role moves them.
- `DeviceEvent`: `DefaultChanged { flow, role, device }` (the new default, `None` when there is no
  longer one) or `Invalidated` (the device of the stream is gone).
- `Follower::new(flow, device)`: follows the default of `flow`; `device` is the id of the device the
  stream is on. Only streams opened on the default get one: a device the user chose by name is
  never moved, and when it disappears the stream fails as before.
  - `moves(event)`: whether `event` moves the stream: a new `Console` default of the same flow that
    is a device other than the current one, or `Invalidated`. A change to no device does not move
    it (if its device went away, `Invalidated` does).
  - `note(event, now)`: records a moving event. Windows sends bursts (one event per role, the
    removal, the invalidation of the stream), so the reopen waits for the burst to settle.
  - `due(now)`: true once `SETTLE` (300 ms) passed since the last moving event, or `SETTLE_MAX`
    (1 s) since the first, so an endless burst still reopens.
  - `opened(device)`: the stream reopened on `device`; clears what was pending.

## PipeWire

The PipeWire streams follow the default by themselves: with the default chosen, playback, the
microphone and the loopback of the default output set no `target.object` and connect with
`AUTOCONNECT` and without `DONT_RECONNECT`, so the session manager moves them when the default
changes. Only a named device or an application stream carries a target.

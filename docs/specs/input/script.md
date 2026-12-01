# coroom-input: script

## script

JSON input script for `coroom join --headless --input-script FILE`: plays a sequence of events without
a window (end-to-end tests and the 1000 Hz mouse gate).

```json
{
  "steps": [
    { "wait_permissions": { "keyboard_mouse": true, "timeout_ms": 10000 } },
    { "event": { "Key": { "code": 30, "pressed": true } } },
    { "wait_ms": 20 },
    { "event": { "Key": { "code": 30, "pressed": false } } },
    { "mouse_moves": { "count": 10000, "hz": 1000, "dx": 1, "dy": 0, "numbered": true } },
    { "events": { "hz": 250, "list": [ { "GamepadButton": { "slot": 2, "button": "A", "pressed": true } } ] } },
    "release_all"
  ]
}
```

Events are those of `InputEvent` as `serde` writes them (`"ReleaseAll"`,
`{"MouseMove": {"dx": 1, "dy": 0}}`, text without a physical key as `{"Text": {"ch": "ñ"}}`…).
`mouse_moves` with `numbered` puts in `dx` the sequence number (1, 2, 3…) so the host can check they
all arrive and in order. Rates are kept against the clock (each event at its time from the start of
the step, without accumulating `sleep` delays). The script does **not** respect permissions by
itself: it is a test tool (also to check that the host drops what is not allowed); `wait_permissions`
waits for them.

- `DEFAULT_PERMISSION_TIMEOUT_MS` (10 000): default wait of `wait_permissions`.
- `Step` (`snake_case` in JSON): `WaitMs(n)` (wait `n` milliseconds), `WaitPermissions {
  keyboard_mouse, gamepad_slot, timeout_ms }` (wait until the host grants these permissions; slot `0`
  means any), `Event(InputEvent)`, `Events { list, hz }` (a list of events at `hz` per second),
  `MouseMoves { count, hz, dx, dy, numbered }` (`count` relative motions at `hz`; with `numbered`,
  `dx` = 1, 2, 3… to check the order), `ReleaseAll`.
- `InputScript { steps }`: the whole script, steps in order. `from_json(text)` reads it (invalid JSON
  is `Backend("invalid input script: …")`), `from_file(path)` reads a file, and `play(target)` plays
  it.
- `ScriptTarget`: where the script goes (the guest session implements it): `send(event)`,
  `allowed()` (current permissions) and `stopped()` (the session ended: the script stops).
- `ScriptReport { events, elapsed, interrupted }`: events sent, duration, and whether it stopped
  because the session ended.
- `period(hz)`: the period of a rate; a rate that is not finite or not in `(0, 100000]` Hz is
  rejected (`invalid script rate`).
- `sleep_until(deadline)`: waits with `sleep` until 1 ms before and spins the rest.
- Waiting for permissions past its timeout fails with the permissions the guest has.

Tests (`script/tests.rs`): the documented example parses and plays (waits are respected: 5 ms, 49
periods of 1 ms and one of 2 ms; nothing leaves before its time, even if the thread is late; 50 moves
at 1000 Hz take about 49 ms between the first and the last), waiting for permissions times out with
an explanation, text without a key is an event too, and bad scripts (such as 0 Hz) are rejected.

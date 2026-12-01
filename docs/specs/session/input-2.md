# coroom-session: remote::input::packet, remote::input::permissions, remote::input::pads, remote::input::mode, remote::input::publish, remote::input::guest, remote::input::link, remote::input::tests

## remote::input::packet

- `packet(guest, timing, events, edge_seq, state) -> bool`: applies a packet; `false` if dropped whole (old,
  or in global/video pause).
  - Anything not after the last applied (or repeated) sequence is dropped.
  - Gap = stale (view no longer matches the guest after a silence release) or non-contiguous sequence.
  - Edges the guest repeats and that were already applied are removed (also in pause: on resume what
    happened meanwhile is not applied).
  - In pause nothing is injected but the view follows the guest.
  - With a gap, the packet's events (the edges of the lost packets come repeated in it, in order) are applied
    and then the diff between the resulting view and the incoming state: the motion and axes of the lost
    packets, and any edge lost past its repeats (a burst longer than the repeat window).
  - Permitted events (keyboard+mouse needs `keyboard_mouse`; gamepad events need the matching slot; control
    always) go to the sink batched per class in order. `ReleaseAll` and a gamepad disconnect close the current
    batch before applying; `GamepadDisconnected` also forgets the passthrough pad.
  - Records per-stage samples and `ledger.record_input_latency(total, queue, network, inject)` when events
    were applied and network time is known.
- `flush_run`: sends the current batch (if any) and clears it, counting applied/dropped. Before each batch it
  tells the sink where the host cursor really is (what the capture sees, in case something moved it),
  normalized to `0..=65535` of the frame like guest positions.

## remote::input::permissions

- `permissions(guest, permissions)`: losing keyboard+mouse or changing an existing slot releases everything.
  On slot change the old gamepad is released (a gamepad that was never created cannot be released: that is
  not another failure) and the new one assigned (failure ⇒ `pad_failed`); the declaration and `told` are
  reset so the guest declares again for the new slot and is told its state. Gaining keyboard+mouse calls
  `sink.prepare()`. A change of `gamepad_raw` or keyboard+mouse re-applies the pad mode.
- `pad_failed(guest, slot, err)`: the virtual gamepad of the slot could not be created: the reason stays in
  the guest's state (its row shows it while it lasts and the guest is told) and the host gets a warning naming
  the guest (once per distinct reason): "Could not create the gamepad of {name} (slot {slot}): what they press
  does not reach the game. The reason and how to fix it are in their row under People." The generic `warn`
  does not fit: once per text and without saying whose gamepad, so the second guest without a gamepad was not
  warned. Name falls back to "guest {id}".
- `retry_pad(guest)`: if the slot's virtual gamepad could not be created, tries again (the host may have fixed
  it meanwhile: udev rule, driver). Done when the guest declares its gamepad, not per packet.
- `gone(guest)`: releases everything and its slot (no warning if the pad never existed).

## remote::input::pads

- `pads(guest, pads)`: passthrough gamepad data of an authenticated guest. Data for a slot other than its own
  is dropped.
  - `Device`: retries a failed pad; the same declaration again (the guest did not see the answer, or its input
    channel reopened) keeps the gamepad as is and re-sends mode and state. A different declaration disconnects
    the active passthrough gamepad and applies the new mode.
  - `Report`: dropped in pause/video pause or unless the guest sends raw; otherwise `sink.raw_report`.
    Consecutive failures reaching `RAW_FAILURES` ⇒ `raw_broke`.
- `raw_broke(guest, err)`: the passthrough gamepad stopped accepting reports: the converted one returns with
  `PadNote::PassthroughStopped` (the sink's error goes to the log) and the guest is told to
  send converted (`GamepadMode raw=false`). Without this the gamepad went dead: the guest only sent raw
  reports, to nothing.
- `forget_pad(guest, slot)`: the guest disconnected that gamepad: the converted one returns.

## remote::input::mode

- `apply_pad_mode(guest)`: sets the guest's gamepad passthrough or converted per its permission, its
  declaration and the pause, and tells it the mode (`GamepadMode`). Without the slot's virtual gamepad there
  is nothing to replace with theirs: that is the reason that counts, not a sink "slot not assigned". Removing
  passthrough recreates the converted gamepad; if that fails, one more `assign_gamepad` attempt; if that fails
  too the reason stays in its row (`pad_failed`).

## remote::input::publish

- `any_pad()`: some guest has a gamepad slot (with its virtual gamepad on the host).
- `forward_outputs()`: rumble and LEDs the system sent to passthrough gamepads, to their guest
  (`GamepadOutput`).
- `forward_rumble()`: what games requested from the motors of converted and wired Xbox gamepads, to the guest
  of that slot (nobody's slot: nothing). Also in pause: the game, not the guest, requests it, and stopping the
  motors must always arrive.
- `pad_report(state, paused)`: what to tell a guest about its gamepad: slot, state on this machine
  (`Failed(first sentence)` / `Paused` / `Ready`) and why converted. `None` without slot.
- `publish(periodic)`: pushes to `GuestStatus` what changed immediately (slot, permissions, gamepad mode) and,
  if `periodic`, also latency and counters of guests with new samples (sorting `LATENCY_WINDOW` samples per
  stage is not done per packet). The guest is told its gamepad state (`GamepadStatus`) only when it changes.
  Periodic publish also sets `ledger.set_input_counts`.

## remote::input::guest

- `GuestInput` (pub, `Clone + Default`): guest input: what the window (or the script) needs from the session.
  Internals: `allowed`, host `frame` size, `report`, `sender`, `stopped`, `pad_modes` (slots whose gamepad the
  host has passthrough, from `GamepadMode`), `pad_outputs` (host output reports, `GamepadOutput`, most
  recent), `pad_rumble` (last motor request per slot, `GamepadRumble`), `pad_reports` (last `GamepadStatus`
  per slot).
  - `send(event)`: sends an event to the host if input is ready (otherwise lost).
  - `ready()`: input channel open. `allowed()`: what the host allows now. `host_frame_size()`. `report()`:
    input latency and counters reported by the host. `sender_stats()`: local sender counters.
  - `set_allowed` (crate): rumble of a slot no longer theirs is dropped (host removed that gamepad). On slot
    change (new, or same slot removed and given back) the host forgot the gamepad and expects another
    declaration, so previous answer and state are cleared. Without this, quickly removing and giving back the
    same slot left the gamepad mute: the gamepad thread did not see the change and kept the declaration as
    answered.
  - `set_frame`, `set_report` (crate).
  - `set_sender` (crate): new connection: the host re-announces each gamepad's mode; outputs cleared; motors
    stop until told otherwise (also at session end); reports cleared.
  - `send_pad(data)`: sends passthrough gamepad data if ready.
  - `set_pad_mode` (crate).
  - `set_pad_report(slot, state, note)` (crate): texts are written by the other end: stored as one line, no
    control characters, bounded to `PAD_REASON_MAX`; empty note ⇒ `None`.
  - `pad_report(slot)`: how the host has the slot's gamepad, if told. `pad_mode(slot)`: whether the host has
    it passthrough (`None`: declaration not answered yet).
  - `push_pad_output` (crate): ignores empty or > `hid::MAX_REPORT_BYTES`; keeps at most `MAX_PAD_OUTPUTS = 64`
    until the gamepad thread collects them (oldest dropped).
  - `set_pad_rumble` (crate): stores if on, removes if off. `stop` (crate): marks stopped and drops the sender.
- `PadReport` (pub): what the host says about the guest's slot gamepad: `state` (created, paused, or not
  created and why) and `note` (why converted, if declared for passthrough).

## remote::input::link

- `impl PadLink for GuestInput`: `event`, `event_at` (timestamped), `pad` (a new `Device` declaration waits
  for its own answer: the previous mode is removed), `answered`, `raw` (default false), `outputs` (drained),
  `rumble` (default `Rumble::OFF`), `unplugged` (logged and kept until the guest loop's tick takes
  it with `GuestInput::take_unplugged` and emits `Trouble::ControllerDisconnected`).
- `impl ScriptTarget for GuestInput`: `send`, `allowed`, `stopped`.
- `QuicLink`: the guest's QUIC connection as `InputLink`: datagrams directly, stream frames through a channel
  to a writer task ("the input stream closed" when gone), remote clock from the `MediaReceiver`.
- `open_guest_input(core, connection, receiver)` (crate): waits up to `KEY_WAIT` (20 ms polling) for the
  pairwise secret with `HOST_PEER_ID` ("no pairwise key with the host: no input will be sent"), builds the
  guest cipher, opens the input stream and writes the preamble ("could not open the input stream: …"),
  spawns the writer task (finishes the stream when the channel closes), spawns the `InputSender` and installs
  it in `core.guest_input`. Errors are returned as text and shown by the caller via `core.warn`.

## remote::input::tests (unit tests, private items)

Rationale kept from the test comments:
- A repeated identical declaration does not recreate the gamepad; mode is re-answered each time.
- When the virtual gamepad cannot be created: previously only a 4 s warning once per session without saying
  whose; the guest's row looked fine and the guest believed its gamepad worked. Now the reason stays in that
  guest's state while it lasts, each guest gets its own warning with its name and slot, each guest is told
  (first sentence only); when the host fixes it, the guest just has to declare again.
- The guest is told its gamepad state only when it changes (ready on slot, paused on host pause or stop
  sharing, why converted).
- A passthrough gamepad whose reports stop being accepted falls back to converted; a single failing report
  does not.
- Declared names/reasons are shown as one clean line.
- Events lost past their repeats are reconciled from the state after the packet's own events (releases, then
  presses: keys then buttons, then missing motion); late packets are dropped; an unchanged repeat injects
  nothing.
- With a tenth of the datagrams of a real `InputSender` lost, every press and release of 300 back-to-back taps
  is injected once and in order and the lost motion is recovered; the slowest edge gets through within the
  repeat window (`timing_assert!`). A click whose datagrams were all lost is injected from its repeats, once.
- Events are batched per class; `ReleaseAll` closes the batch; non-permitted events do not break a batch.
- Text without a physical key is keyboard input and needs the keyboard+mouse permission.
- Texts are typed once and in order despite losses and repeats, also after a reconciled gap.
- Nothing is injected while nothing is shared (on Windows `SendInput` and gamepads do not depend on capture);
  the host pause is not lifted by sharing again.
- Video off: only that guest's input is dropped; its gamepad keeps its slot.
- A silent guest is released once and then reconciled.
- Stats are published on a cadence; immediate changes go out at once.
- Note: `the_guest_is_told_how_its_pad_is_only_when_it_changes` asserts the note contains "tal cual": that text
  comes from `coroom_input::inject::RecordingSink::without_raw` (other crate), not from this module.

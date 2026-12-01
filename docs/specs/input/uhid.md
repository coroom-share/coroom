# coroom-input: UHID gamepads

## inject::uhid (Linux, feature `linux-portal`)

Raw gamepads on the Linux host: one **UHID** device per slot (`/dev/uhid`).

The kernel creates a HID device with the descriptor, name, bus and VID/PID of the guest's physical
gamepad and gives it its usual driver (`hid-generic`, `hid-playstation`, `hid-nintendo`…): for the
system, Steam and games it is that gamepad plugged in. Every input report from the guest is written
as is (`UHID_INPUT2`).

What the driver asks of the gamepad comes back through the `uhid` thread of each device:

- `UHID_OUTPUT` (rumble, lights): to the queue of `UhidPad::take_outputs`, which the session sends to
  the guest to write to its gamepad. It is what arrives when the driver writes the report on the
  interrupt channel (`hid_hw_output_report`: `hid-playstation`, `hid-nintendo`, `hid-microsoft`, SDL's
  or Steam's `hidraw`);
- `UHID_SET_REPORT` of an **output** report: to that queue too. It is the rumble of drivers that send
  it as a `SET_REPORT` request (`hid_hw_request` or `hid_hw_raw_request`: `hid-sony` with the
  DualShock 3, `hid-dr`, `hid-lg*`, `hid-pl`, `hid-zpff`…), and the lights of `hid-input` in some
  cases. It is answered with success at once;
- `UHID_SET_REPORT` of a feature report: accepted (not sent to the guest);
- `UHID_GET_REPORT` of a feature report (calibration, firmware): answered with the one the guest read
  when it connected its gamepad, or with `EIO` if it does not have it.

Both carry the bytes as the driver left them, report number first (0 if the descriptor does not use
them): the protocol format, the same `hidraw` writes on the guest.

Events are `struct uhid_event` of `linux/uhid.h` (packed: the `u32` type and the union of requests,
in native order); they are written and read here as bytes, without `unsafe`, with the offsets of that
header (checked in tests).

### Items

- `UHID_PATH` (`/dev/uhid`). `UHID_HELP`: how to give access to `/dev/uhid` (the udev rule
  `KERNEL=="uhid", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uhid"`, for example in
  `/etc/udev/rules.d/60-coroom-uhid.rules`, reload udev and log in again; meanwhile the gamepad goes
  converted).
- `BUS_VIRTUAL` (`0x06`, `linux/input.h`): where a gamepad goes whose driver only accepts real USB.
- `BIND_WAIT` (2 s): how long to wait for a host driver to take the device (`UHID_START`). The kernel
  probes it as soon as it is created: if nothing arrives in this time, no driver wanted it.
- `NO_DRIVER_ON_USB`: message for a gamepad going on the virtual bus with `hid-generic` (axes and
  buttons arrive; wheel force and what only that driver does, not). `GONE`: the `uhid` thread can no
  longer read what the driver asks, so rumble and lights no longer reach the guest.
- `EVENT_SIZE`: bytes of `struct uhid_event`: the type and the largest request (`uhid_create2_req`),
  `4 + 276 + 4096`. `DATA_MAX` is `UHID_DATA_MAX` (4096). Report types `UHID_FEATURE_REPORT` (0) and
  `UHID_OUTPUT_REPORT` (1); `EIO` (5) for a feature report the guest did not read.
- `put_text(out, at, len, text)`: copies `text` into a NUL-terminated field of `len` bytes, cut at a
  whole character.
- `create2_event(device, phys, descriptor)`: `UHID_CREATE2` (`uhid_create2_req`: `name[128]`,
  `phys[64]`, `uniq[64]`, `rd_size` u16, `bus` u16, `vendor`, `product`, `version`, `country` u32 and
  `rd_data[4096]`).
- `input2_event(data)`: `UHID_INPUT2` (`uhid_input2_req`: `size` u16 and `data[4096]`).
- `get_report_reply(id, result)`: `UHID_GET_REPORT_REPLY` (`id` u32, `err` u16, `size` u16,
  `data[4096]`). `set_report_reply(id, errno)`: `UHID_SET_REPORT_REPLY` (`id` u32, `err` u16).
- `Request`: what the driver asks of the device: `Output(bytes)` (`UHID_OUTPUT` of an output report,
  report number first), `GetReport { id, number, kind }` (`kind` 0 is feature), `SetReport { id,
  kind, data }` (`kind` 0 feature, 1 output; data with the report number first) and `Other` (`START`,
  `OPEN`, `CLOSE`…: nothing to do).
- `parse_request(event)`: reads a kernel event (`uhid_output_req`: `data[4096]`, `size` u16, `rtype`
  u8; `uhid_get_report_req`: `id` u32, `rnum` u8, `rtype` u8; `uhid_set_report_req`: `id` u32, `rnum`
  u8, `rtype` u8, `size` u16, `data[4096]`). A size beyond the event is cut, never read out of bounds.
- `event_name(kind)` and `trace_kernel_event(event)`: for diagnostics, every kernel event with its
  bytes.
- `bound_driver(phys)`: the kernel HID device with that `phys` and its driver (`None` if none took
  it).
- `UhidPad`: raw gamepad of a slot (it counts the input reports written, to log the first ones).
  - `create(slot, device)`: creates the device of the slot like `device` (which must be HID) and, if
    no driver takes it, on the virtual bus (`create_virtual`).
  - `create_bound(slot, device)`: creates it like `device`, on its bus. `None` when no host driver
    takes it: its own requires the real USB device (`hid_is_usb`, like `hid-logitech` with wheels) and
    `hid-generic` yields it.
  - `create_virtual(slot, device)`: creates it on the virtual bus, where drivers that only accept USB
    do not recognise it and `hid-generic` takes it: axes and buttons arrive, not what only that driver
    does.
  - `start(...)` launches the `uhid` thread of the created device. `input(data)` writes an input
    report. `take_outputs()`: output reports since the last call. Dropping it destroys the device.
- `open_bound(...)`: creates the device and waits for a host driver to take it (`UHID_START`, which
  the kernel sends as soon as the driver starts the device). `None` if none takes it within
  `BIND_WAIT` (the device is destroyed). Blocking: here and in the thread it only reads when `poll`
  says there is something.
- `wait_start(file, wait)`: reads what the kernel sends until `UHID_START` (`true`) or until `wait`
  passes (`false`). Before `START` the driver cannot ask anything of the device.
- `Feature`: a feature report, number and bytes. `hid_parts(device)`: the descriptor and feature
  reports of a HID gamepad (`UHID only recreates HID gamepads` otherwise).
- `no_driver(device)`: a gamepad no host driver wanted, not even on the virtual bus.
- `serve(...)`: the `uhid` thread: answers what the driver asks and passes output reports to the
  session. It waits for something at most 100 ms to see whether it must stop; rumble that comes as
  `SET_REPORT` leaves like that of `UHID_OUTPUT`.
- The `phys` of a slot device is `coroom/slot-{slot}`.

### Tests

`inject/uhid/tests*.rs`: every `UHID_CREATE2` field at its offset (`sizeof(struct uhid_event)` is
`4 + sizeof(struct uhid_create2_req)`), the input and reply layouts, request parsing (out-of-range
sizes are cut), and the `uhid` thread over a pair of datagram sockets (one event per datagram, like
`/dev/uhid`): `UHID_OUTPUT` (hid-playstation, hidraw) and output `SET_REPORT` (hid-sony, hid-dr) reach
the queue and are acknowledged, a feature `SET_REPORT` is answered but is not rumble, and a feature
`GET_REPORT` is answered with what the guest read. Ignored tests with `/dev/uhid`: a gamepad that
`hid-generic` takes on USB stays on its bus; a Logitech wheel in native mode, which `hid-logitech`
recognises by VID/PID but only accepts on real USB, goes to the virtual bus.

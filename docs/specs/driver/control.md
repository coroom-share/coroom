# driver: control device

`Root\coroomvhid`: a HID source driver of the Virtual HID Framework. `COROOM_VHID_IOCTL_CREATE`
makes a gamepad with `VhfCreate`, with the VID/PID, version and report descriptor of the client (the
guest's gamepad as it is, or the generic one of `report_descriptor.inc`). Input reports go to
`VhfReadReportSubmit` (VHF buffers them); the output and feature reports Windows sends (rumble,
lights, modes) wait in a ring until the client takes them; feature reads are answered with the
reports the client gave at creation, without a round trip. The device is exclusive: one client,
and closing its handle removes its gamepads.

## setup (`control.c`)

- `CoroomAddControl`: allocates and zeroes the control context, numbers the pads, creates the
  wait lock, a **sequential** default queue (creating, feeding and destroying gamepads never
  overlap) with `CoroomEvtControlIoctl`, and the periodic watchdog timer
  (`COROOM_WATCHDOG_PERIOD_MS`).

## pads

- `CoroomCreatePad` (`pad.c`, `CREATE`): retrieves the header, copies it, and checks the pad
  number, the three lengths against their limits and that the input length is exactly the header
  plus the three blobs (`STATUS_INVALID_PARAMETER` otherwise). Copies the descriptor and the
  feature blob into new allocations and validates the copy with `CoroomFeaturesAreValid`. Creating
  a pad that exists replaces it (`CoroomDestroyPad` first). Creates a `WDFIOTARGET` opened by file
  on the stack below. Under the lock, fills the pad before VHF starts (hidclass reads features
  right away): descriptor, `Numbered`, features, rest report, `LastInputTick`, target, `Live`.
  Then `VhfCreate` with the pad as client context, the four async callbacks and the container ID,
  stores the handle under the lock, and `VhfStart`. A failure after the pad is live destroys it;
  earlier ones free what was allocated.
- Container IDs: `{9A4E3C55-0B5F-4F0C-8F6D-6C7A3E1B2D00}` with the last byte replaced by the pad
  number, so Windows shows each gamepad as its own device.
- `CoroomDestroyPad`: under the lock clears `Live` and takes the VHF handle and the target; then,
  without the lock, `VhfDelete(vhf, TRUE)` (no callback runs once it returns) and deletes the
  target; then, under the lock, takes the descriptor and features and clears the lengths, and frees
  them. Safe on a pad that does not exist.
- `CoroomDestroyAllPads`: every pad.
- `CoroomDestroyRequest` (`DESTROY`): exactly one byte, a valid pad number.
- `CoroomFeaturesAreValid`: the blob is a sequence of `UINT16` lengths each followed by a report;
  at most `MAX_FEATURES` entries, each of `1..MAX_REPORT` bytes, ending exactly at the blob end.
- `CoroomDescriptorHasReportIds`: walks the descriptor items (long items, prefix `0xFE`, carry
  their size in the next byte) and reports whether there is a Report ID global item (tag `0x84`).

## I/O (`control_ioctl.c`)

- `CoroomEvtControlIoctl`: dispatches the control IOCTLs and completes the request with the
  status; unknown codes get `STATUS_INVALID_DEVICE_REQUEST`. `GET_INFO` answers protocol, kind
  control, `Slot = MAX_PADS` and the number of live pads.
- `CoroomInput` (`INPUT`): checks pad and length (exact input length), copies the report into
  `LastInput` under the lock, updates the tick, clears `Resting` and submits it.
- `CoroomSubmitLocked`: hands a report to VHF with the lock held; `STATUS_DEVICE_NOT_CONNECTED`
  when the pad is not live. The packet report ID is the first byte when the descriptor numbers
  reports, else 0.
- `CoroomTakeOutput` (`TAKE_OUTPUT`): requires an output buffer of
  `OUTPUT_HEADER_SIZE + MAX_REPORT`; pops the oldest ring entry under the lock and copies header
  and data out after releasing it; zero bytes when the ring is empty.
- `CoroomEvtControlWatchdog`: for every live pad with a rest report that is not resting and has
  had no input for `COROOM_VHID_WATCHDOG_MS`, marks it resting and submits the rest report (the
  client stopped, hung or too slow: nothing stays pressed).

## VHF callbacks (`vhf.c`)

Each one completes its VHF operation with `VhfAsyncOperationComplete`.

- `CoroomPushOutput`: keeps an output for the client. Rejects a NULL packet, a NULL buffer with a
  length, or more than `MAX_REPORT` bytes; `STATUS_DEVICE_NOT_CONNECTED` when the pad is not live.
  When the ring is full the oldest entry goes.
- `CoroomEvtVhfWriteReport`, `CoroomEvtVhfSetFeature`: push the packet as `OUTPUT_REPORT` or
  `OUTPUT_FEATURE`.
- `CoroomEvtVhfGetFeature`: answers a feature read with the report the client gave for that ID
  (the packet report ID, or the first buffer byte when that is 0). The buffer is zeroed and the
  report copied; `STATUS_BUFFER_TOO_SMALL` when it does not fit, `STATUS_NOT_SUPPORTED` when there
  is no such report.
- `CoroomEvtVhfGetInputReport` (`HidD_GetInputReport`): the last input report the client sent, if
  it has that ID. Without report IDs, Windows may leave room for a leading zero: when the buffer is
  larger than the report, the report is copied one byte in.

# coroom-proto: hid, hid::parse

## hid

Minimal HID report descriptor reader (HID 1.11, §6.2.2) for raw gamepads. The guest sends its pad's descriptor and the host creates an identical device; both first read it with `parse` to learn:

- which top-level **application collections** it declares (`HidSummary::applications`): a controller (`Generic Desktop` / `Joystick`, `Game Pad` or `Multi-axis Controller`) or something that types or moves the pointer (keyboard, keypad, mouse, system control, consumer control), which the host only accepts from a guest with keyboard-and-mouse permission;
- which **feature reports** it has and their size (`HidSummary::features`): the guest reads them from the pad when connecting it and the host returns them when the driver asks (e.g. calibration reports of some pads);
- the size of the largest **input report** (`max_input`);
- which **output reports** it has and their size (`outputs`): rumble and lights the host driver sends go back to the guest and are written to its pad with the exact size the descriptor declares (`fit_output`).

It does not interpret buttons or axes: the host device gets reports untouched. It parses network data, without `unsafe` and with limits: `MAX_DESCRIPTOR` bytes, global stack of `MAX_PUSH` levels and `MAX_DECLARED_REPORT_BYTES` per declared report. What travels on the network (each input or output report) has its own limit, `MAX_REPORT_BYTES`.

| Constant | Value | Meaning |
|---|---|---|
| `MAX_DESCRIPTOR` | 4096 | max descriptor size (Linux `HID_MAX_DESCRIPTOR_SIZE`) |
| `MAX_REPORT_BYTES` | 512 | max report travelling on the network, report id included |
| `MAX_DECLARED_REPORT_BYTES` | 4096 | max report declared in the descriptor, id included (Linux `UHID_DATA_MAX`). Larger than `MAX_REPORT_BYTES` because some Bluetooth pads declare output reports up to 547 bytes (`0x19`, `0x39`, for audio) while the ones actually used (`0x11`, `0x31`, 78 bytes) fit easily; with the network limit such pads could not be sent raw |
| `MAX_PUSH` | 8 | max `Push` nesting |
| `PAGE_GENERIC_DESKTOP` / `PAGE_CONSUMER` | 0x01 / 0x0C | usage pages |

- `Application { page, usage }`: `is_controller()` (Generic Desktop usage 0x04/0x05/0x08), `is_keyboard_or_mouse()` (Generic Desktop 0x01/0x02/0x06/0x07/0x80, or Consumer 0x01).
- `HidSummary { applications (in order), features ((id, bytes) — id 0 if no ids, bytes count the id byte), max_input, max_output (largest, id included), outputs ((id, bytes) like features), report_ids }`.
  - `has_controller()`, `has_keyboard_or_mouse()`.
  - `output_len(id)`: bytes of output report `id` as written to `hidraw` / `hidapi`: always with the id byte in front, 0 if the descriptor uses no ids. `None` if not declared.
  - `fit_output(data)`: an output report (`data[0]` = id, 0 without ids) resized to its declared size: truncated if padded up to the collection's largest (Windows does this) or zero-filled if short; passed unchanged if not declared.
- `HidError`: `Size(len)` (empty or > `MAX_DESCRIPTOR`), `Truncated` (item past the end), `Stack` (`Push` without room or `Pop` without `Push`), `Collection` (unbalanced `End Collection`), `ReportTooLarge` (> `MAX_DECLARED_REPORT_BYTES`). English `Display`.

## hid::parse

- `parse(descriptor) -> Result<HidSummary, HidError>`.
- Items: long items (prefix `0xFE`) are skipped using their size byte; short items carry 0, 1, 2 or 4 data bytes (size code 3 = 4), little-endian.
- Main items Input (0x8), Output (0x9), Feature (0xB) add `report_size × report_count` bits to the report keyed by (kind, report id); Collection (0xA) of type Application (0x01) at depth 0 records an `Application` using the last local Usage (a 32-bit Usage carries its page in the high 16 bits, overriding the global page); End Collection (0xC) decrements depth. Globals: Usage Page, Report Size, Report ID, Report Count, Push, Pop. Local: Usage.
- Report byte length = `ceil(bits / 8)` + 1 if it has a non-zero id. `report_ids` is true if any id is non-zero.

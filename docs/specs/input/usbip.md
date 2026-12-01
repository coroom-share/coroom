# coroom-input: virtual USB gamepads

## inject::usbip (Linux, feature `linux-portal`)

Raw gamepads as a **USB device** on the Linux host, through `vhci-hcd` (USB/IP).

Some kernel HID drivers only accept the real USB device (`hid_is_usb`): with a UHID device they fail
the probe, `hid-generic` yields it and the gamepad is left without a driver. That is the case of
`hid-logitech` with wheels. For them coroom attaches to the kernel's virtual USB controller
(`vhci-hcd`) a USB device that presents itself as the guest's gamepad: its device and configuration
descriptors, the HID descriptor and the report descriptor, with its VID/PID and its revision
(`bcdDevice`). The kernel enumerates it like any USB, `usbhid` takes it and gives it its usual
driver, which treats it as if plugged in: a Logitech wheel in compatibility mode receives from
`hid-logitech` the mode switch command (which goes to the guest's real wheel like any output report)
and comes back in its native mode, with range, autocentre and force.

The host uses it only when no driver takes the gamepad through UHID ([uhid](uhid.md)): gamepads that
work through UHID stay there.

How it attaches: the kernel speaks USB/IP over a stream socket given by writing
`port fd devid speed` to `attach` of `vhci_hcd.0` (what `usbip attach` does after talking to the
server). Here the other end of the socket is this module, acting as the server: it answers every
`USBIP_CMD_SUBMIT` (control requests of endpoint 0 and the interrupt endpoints) and every
`USBIP_CMD_UNLINK`. Closing the socket makes the kernel disconnect the device, also if coroom dies.

- Interrupt IN endpoint (`0x81`): every report from the guest completes the oldest pending request; if
  there is none, it waits for the next (like a USB device answering NAK until it has data).
- Outputs (endpoint `0x01` or `SET_REPORT` of an output report): to the queue of
  `UsbPad::take_outputs`, report number first (0 if the descriptor does not use them), like
  [uhid](uhid.md).
- Feature `GET_REPORT`: the one the guest read when it connected its gamepad; input `GET_REPORT`: the
  last one that arrived.

USB/IP messages are in network order (`Documentation/usb/usbip_protocol.rst`).

### Items

- `VHCI_PATH` (`/sys/devices/platform/vhci_hcd.0`): the virtual USB controller. `VHCI_HELP`: how to
  give access to `vhci-hcd` (run `setup-vhci.sh` once, shipped in the Flatpak and in `tools/`; it
  loads the module and grants the permission; meanwhile the gamepad goes on the virtual bus without
  its driver's functions). `READ_ONLY_HELP`: inside the Flatpak `/sys` is read-only and the host
  helper is needed.
- `HELPER_SOCKET` (`coroom-vhci/attach.sock`, inside `$XDG_RUNTIME_DIR`): the helper's socket.
- `ATTACH_TRIES` (3): ports tried if another takes the chosen one in between; `EBUSY` (16): the port
  is in use. `HELPER_TIMEOUT` (5 s): wait for the helper.
- `HEADER` (48): bytes of each message header (`struct usbip_header`). `EPIPE` (-32): the endpoint
  refuses the request (STALL). `ECONNRESET` (-104): the request was cancelled before being answered.
  Speeds from `enum usb_device_speed`. `BCD_HID` (`0x0111`): the HID version declared (Windows does
  not give the gamepad's, and no driver decides by it). `MAX_QUEUED` (64): input reports kept while
  the kernel asks for none. `PRODUCT_STRING` (1): index of the product string.
- `Command`: a request from the kernel: `Submit(Submit)` (`USBIP_CMD_SUBMIT`) or `Unlink { seqnum,
  target }` (`USBIP_CMD_UNLINK`: cancel request `target`).
- `Submit { seqnum, input, ep, length, packets, setup, data }`: a transfer the kernel asks for:
  request number (the reply carries the same), whether it is IN (the device sends data), endpoint (0
  to 15), bytes asked or sent, isochronous packets (0 when not), `SETUP` packet (endpoint 0 only) and
  the data of an OUT transfer.
- `read_command(stream)`: reads a kernel request, header and data if any; `Ok(None)` when the kernel
  closed the socket. No endpoint here is isochronous, but their descriptors (16 bytes each) are read so
  the stream does not lose its place.
- `ret_submit(seqnum, status, data, actual)`: `USBIP_RET_SUBMIT`: the result and, for an IN transfer,
  the data; for an OUT one `data` is empty and `actual` says how many bytes were accepted.
  `ret_unlink(seqnum, status)`: `USBIP_RET_UNLINK`.
- `Reply::{Data(bytes) (IN data, already cut to what was asked), Ack (OUT accepted), Stall}`.
- `UsbModel`: the USB device presented: its descriptors and what it can answer.
  - `new(device)`: the USB device of `device` (which must be HID); `version` is its `bcdDevice` and
    the name its product string (Linux names the device like that, without a separate manufacturer).
    Up to 64 bytes per report fits a full-speed USB (like almost every gamepad); otherwise high speed,
    with packets up to 1024.
  - `speed()`: device speed (`enum usb_device_speed`).
  - `interrupt_out(data)`: what arrives on the OUT endpoint, as an output report in protocol format.
  - `control(setup, data, last_input)`: answers a control request: the reply and, for an output
    report, what to send to the guest's gamepad. Handles `GET_DESCRIPTOR` (device, configuration,
    string, and the interface's HID and report descriptors), `GET_STATUS`, `GET_CONFIGURATION`,
    `GET_INTERFACE`, the standard setters (`CLEAR_FEATURE`, `SET_FEATURE`, `SET_ADDRESS`,
    `SET_CONFIGURATION`, `SET_INTERFACE`), `GET_REPORT` (the guest keeps reports with their number
    first, 0 too), `GET_IDLE`, `GET_PROTOCOL`, `SET_REPORT` (output goes to the gamepad, feature is
    accepted), `SET_IDLE` and `SET_PROTOCOL`; anything else STALLs.
- `string_descriptor(text)`: UTF-16LE string descriptor, cut to what fits its one-byte length.
- `free_ports(status)`: the free ports of the USB 2.0 hub of `vhci-hcd` in its `status` files
  (`hub port sta spd dev sockfd local_busid`; free is `sta` 4, `VDEV_ST_NULL`), in order.
- `attach_direct(vhci, kernel, devid, speed)`: attaches socket `kernel` by writing to `attach`; returns
  the port taken; if another takes it in between (`EBUSY`), the next free one.
- `helper_socket()`: the host helper's socket in `$XDG_RUNTIME_DIR`. `attach_by_helper(...)`: asks
  the host helper to attach socket `kernel` (passed with `SCM_RIGHTS`); returns the port.
  `parse_helper_reply(reply)`: the helper answers `ok PORT` or `error REASON`.
- `Shared`: what the `usbip` thread and the input writer share: pending IN requests of endpoint
  `0x81` (number and bytes asked), input reports that arrived without a pending request, and the last
  input report (for `GET_REPORT`).
- `UsbPad`: raw gamepad of a slot attached as virtual USB.
  - `attach(slot, device)`: attaches to `vhci-hcd` a USB device like `device`. Directly when `attach`
    is writable; otherwise (the Flatpak, with read-only `/sys`) through the host helper
    (`coroom-vhci-attach`). `attach_at(..., helper)` always uses the helper at that path (for tests).
    Once attached, the kernel holds its own reference to the socket.
  - `input(data)`: an input report. `take_outputs()`: output reports since the last call. Dropping it
    shuts the socket: the kernel disconnects the device and frees the port.
- `serve(...)`: the `usbip` thread: answers the kernel until the socket closes.

### Tests

`inject/usbip/tests*.rs` with a sample wheel (one 16-bit axis, 8 buttons and a 7-byte output report,
no report numbers): the first 8 bytes the kernel reads; configuration, HID interface 0 with two
endpoints, HID descriptor, IN and OUT; the `hid-lg4ff` mode switch as an output `SET_REPORT` (type 2)
or through the OUT endpoint reaches the queue; a feature `SET_REPORT` does not; unknown requests
STALL; `free_ports` and helper replies. A fake `vhci-hcd` on the other end of a socket enumerates the
device, waits for an input report, cancels a request (`-ECONNRESET`), sends an output and closes.
Ignored tests: through the `coroom-vhci-attach` helper (binary in `COROOM_VHCI_ATTACH_BIN`, started
per connection as systemd does) or the systemd socket `setup-vhci.sh` installs; and with `vhci-hcd`
loaded and `attach` writable, a wheel in native mode is started by `hid-logitech` as if plugged in,
with force feedback and the 900° range of `lg4ff_init`, and one in compatibility mode receives the
mode switch.

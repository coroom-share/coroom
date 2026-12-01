# coroom-vhci-attach

## coroom-vhci-attach

Linux host helper that attaches to `vhci-hcd` the gamepads coroom presents as virtual USB
(`coroom_input::inject::usbip`). Needed when coroom cannot write `/sys/devices/platform/vhci_hcd.0/attach` (in the
Flatpak `/sys` is read only). Started by systemd as the session user, who has permission on `attach`
(`tools/setup-vhci.sh`): `coroom-vhci.socket` with `Accept=yes`, one instance per connection, the connection on
stdin (`StandardInput=socket`). On non-Linux the binary just prints that it only works on Linux and fails.

Protocol: request line `attach DEVID SPEED` with coroom's USB/IP socket attached (`SCM_RIGHTS`). The helper checks it
is a stream socket, picks a free port of the USB 2.0 hub of `vhci-hcd`, writes `port fd devid speed` to `attach` and
replies `ok PORT` or `error REASON`. It does nothing else: it reads/writes no file other than the `status*` files and
`attach` of `vhci-hcd`, and executes nothing.

## coroom-vhci-attach::helper

- `VHCI` = `/sys/devices/platform/vhci_hcd.0`; `SPEEDS` = 1, 2, 3 (`enum usb_device_speed`: low, full, high);
  `TRIES` = 3 ports tried if another program takes the chosen one meanwhile; `TIMEOUT` = 5 s send/receive.
- `main()`: sets socket timeouts on stdin, runs `handle`, sends the reply line, exit code success/failure.
- `handle(conn, vhci) -> Result<port, String>`: reads one message (≤256 bytes, up to 4 fds, `CMSG_CLOEXEC`), parses
  the request, requires exactly one attached fd of type `SOCK_STREAM`, then `attach`. The kernel takes its own
  reference to the socket when `attach` is written; ours closes on return.
- `parse_request(text)`: strict `attach DEVID SPEED`; `devid != 0`, speed in `SPEEDS`, no extra fields.
- `free_ports(status)`: ports in state 4 (`VDEV_ST_NULL`) of hub `hs` from the `status` files
  (`hub port sta spd dev sockfd local_busid`), in order.
- `attach(vhci, fd, devid, speed)`: concatenates sorted `status*` files, tries up to `TRIES` free ports writing to
  `attach`; on failure (taken meanwhile or no permission) tries the next, else returns the last reason.
- Errors (sent as `error REASON`): `could not read the request: …`, `invalid request`,
  `expected one attached socket`, `the attachment is not a stream socket`, `vhci-hcd is not loaded: …`,
  `vhci-hcd has no free ports`, `could not write to attach: …`.
- Tests (`helper/tests.rs`) run `handle` against a fake `vhci-hcd` (a directory with `status` and a plain `attach`
  file); without an attached socket nothing is written.


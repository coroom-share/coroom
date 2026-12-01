# Unsafe code

Each `unsafe` block, keyed by crate and function, with the invariant that makes it sound. The code carries no `SAFETY:` comments for these blocks; this file is their record.

Per-crate records: [`coroom-input`](unsafe-input.md), [`coroom-audio`](unsafe-audio.md),
[`coroom-codec`](unsafe-codec.md), [`coroom-android`](unsafe-android.md),
[`coroom-capture`](unsafe-capture.md), [`coroom-render`](unsafe-render.md),
[`coroom` desktop](unsafe-desktop.md).

## `coroom-transport` quic::timers::high_resolution_timers (SetProcessInformation)

`GetCurrentProcess` returns a pseudo-handle that must not be closed; `state` is a valid
`PROCESS_POWER_THROTTLING_STATE` that lives for the whole call and its size is the one passed.
Windows versions before 11 reject the bit with an error, which is only logged.

## `coroom-transport` quic::timers::high_resolution_timers (timeBeginPeriod)

`timeBeginPeriod` only takes the period in milliseconds and touches no memory of ours; the period
stays requested until the process exits.

## `coroom-transport` nat::gateway::win32::default_route

Win32 without a safe wrapper. `GetIpForwardTable2` fills `table` with a table we own until
`FreeMibTable`; it is only read inside the `unsafe` block (rows via `from_raw_parts` over
`NumEntries`) and freed exactly once.

## `coroom-transport` nat::gateway::win32::adapter_mtu

Win32 without a safe wrapper. `first` points to `size` bytes we own; the system writes a linked
list of adapters there (or asks for more room in `size`), and the list is only walked if the call
reported that it filled it (`NO_ERROR`).

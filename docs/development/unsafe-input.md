# Unsafe code: `coroom-input`

Part of the [unsafe record](unsafe.md).

## `coroom-input` hidraw::device::HidrawDevice::read_features (Updater::new)

`HIDIOCGFEATURE` has no safe wrapper. The opcode is `HIDIOCGFEATURE` built with the size of `buffer`
(512 bytes), which lives for the whole call; the kernel writes at most that many bytes into it.

## `coroom-input` hidraw::device::HidrawDevice::read_features (ioctl)

The `Updater` describes a valid `HIDIOCGFEATURE` on a `hidraw` node opened by `HidrawDevice::open`;
a failure only skips that feature report.

## `coroom-input` hidwin::origin::HidOrigin::of (CM_Get_Device_Interface_PropertyW)

CfgMgr32 has no safe wrapper. `interface` is NUL-terminated and lives for the whole call; `kind` and
`size` point to locals of `property`, and `buffer` is null or holds `*size` bytes.

## `coroom-input` hidwin::origin::HidOrigin::of (CM_Locate_DevNodeW)

`instance` is the NUL-terminated UTF-16 string Windows just returned; `node` is a local the call
writes.

## `coroom-input` hidwin::origin::HidOrigin::of (CM_Get_Parent)

`node` is a device node Windows just returned and `parent` is a local the call writes.

## `coroom-input` hidwin::origin::node_property

CfgMgr32 has no safe wrapper. `node` comes from Windows and `key` is a constant; `kind` and `size`
point to locals of `property`, and `buffer` is null or holds `*size` bytes.

## `coroom-input` inject::xkb::keymap::OwnedKeymap (Send)

libxkbcommon keeps no per-thread state; what it does not allow is using the same object from two
threads at once (its reference counts are not atomic). This keymap is never cloned, its context is
its own (created for it in `TextKeymap::build`, and the one created there is dropped before
returning), and the `xkb_state`s that reference it live only inside one lookup with `&self`. As
`OwnedKeymap` is not `Sync`, moving the `TextKeymap` to another thread (the `ei` thread creates it and
the `inject` thread queries it, always behind the `EiState` mutex) never allows two uses at once.

## `coroom-input` inject::windows::system_key_repeat

`SPI_GETKEYBOARDDELAY` and `SPI_GETKEYBOARDSPEED` write one `DWORD` to `pvparam`; they get pointers to
local `u32`s valid during the call, and `uiparam` is ignored.

## `coroom-input` inject::windows::inputs::SendInputSink::send

`inputs` is a valid slice of initialised `INPUT`s and `cbsize` is the size of `INPUT`, as the API
requires; `SendInput` only reads the slice during the call.

## `coroom-input` inject::windows::cursor::per_monitor_aware

`SetThreadDpiAwarenessContext` changes the DPI context of the calling thread only; the value is a
system constant.

## `coroom-input` inject::windows::cursor::virtual_desktop

`GetSystemMetrics` has no preconditions; it only reads system metrics.

## `coroom-input` inject::windows::cursor::target_pixel

`GetSystemMetrics` has no preconditions; it only reads system metrics.

## `coroom-input` inject::windows::cursor::place_cursor (GetCursorPos)

`landed` is a local `POINT` valid for writing during the call.

## `coroom-input` inject::windows::cursor::place_cursor (SetCursorPos)

`SetCursorPos` accepts any coordinate (it clips it to the desktop) and touches no memory of ours.

## `coroom-input` inject::windows_vhid::driver::handle::OwnedHandle (Send)

A Windows file `HANDLE` can be used from any thread; here only whoever holds the `Mutex` of
`VhidGamepads` uses it, and it is closed once, in `Drop`.

## `coroom-input` inject::windows_vhid::driver::handle::OwnedHandle::drop

The handle was opened by `open_path` and is only closed here, once.

## `coroom-input` inject::windows_vhid::driver::handle::open_path

`path` is NUL-terminated and lives during the call; the other arguments are values or `None` (no
security attributes, no template). The handle is synchronous (no `OVERLAPPED`).

## `coroom-input` inject::windows_vhid::driver::handle::control

The handle is open and synchronous; `input` and `output` are slices that live during the call, passed
with their exact lengths (or `None` when empty), and `returned` is a local.

## `coroom-input` inject::windows_vhid::driver::handle::interfaces (CM_Get_Device_Interface_List_SizeW)

`len` and `guid` are locals that live during the call; no device id is given (every interface of the
class).

## `coroom-input` inject::windows_vhid::driver::handle::interfaces (CM_Get_Device_Interface_ListW)

`buffer` holds the `len` characters the API asked for and lives during the call, as does `guid`. The
list may grow between both calls (`CR_BUFFER_SMALL`), which is retried rather than read.

## `coroom-input` send::sender::fine_timers (SetProcessInformation)

`GetCurrentProcess` returns a pseudo-handle that must not be closed; `state` is a valid
`PROCESS_POWER_THROTTLING_STATE` that lives for the whole call and its size is the one passed. Windows
versions before 11 reject the bit with an error, which is only logged.

## `coroom-input` send::sender::fine_timers (timeBeginPeriod)

`timeBeginPeriod` only takes the period in milliseconds and touches no memory of ours; the period
stays requested until the process exits.

## `coroom-input` tests/windows_driver.rs xinput_pads (XInputGetState)

`state` is a local that lives during the call; XInput writes its state there.

## `coroom-input` tests/windows_driver.rs the_installed_driver_creates_raw_xbox_and_generic_pads (XInputSetState)

`vibration` is a local that lives during the call; XInput only reads it.

## `coroom-input` gamepad::desktop::xinput_poll::x_state (XInputGetState)

`state` is a zeroed local `XINPUT_STATE` that lives during the call; XInput only writes its state
there and keeps no pointer to it. The user index is 0 to 3 (`X_USERS`); any other result than
`ERROR_SUCCESS` means no controller there and the local is not read.

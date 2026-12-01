# Unsafe code: `coroom-audio`

Part of the [unsafe record](unsafe.md).

## `coroom-audio` platform::realtime::linux::promote (gettid)

`gettid` has no preconditions and cannot fail.

## `coroom-audio` platform::realtime::linux::set_fifo

`param` lives for the whole call; pid 0 is the calling thread (on Linux scheduling is per
thread).

## `coroom-audio` platform::realtime::linux::limit_rttime (getrlimit)

`current` lives for the whole call and has the type the call expects.

## `coroom-audio` platform::realtime::linux::limit_rttime (setrlimit)

`limit` lives for the whole call; it only lowers the limit, which needs no privilege.

## `coroom-audio` platform::realtime::windows::promote (AvSetMmThreadCharacteristicsW)

MMCSS (avrt.dll) without a safe wrapper. The task name is a constant NUL-terminated string and
`index` lives for the whole call. The handle stays associated with the thread: Windows releases it
when the thread ends.

## `coroom-audio` platform::realtime::windows::promote (AvSetMmThreadPriority)

`task` is the handle `AvSetMmThreadCharacteristicsW` has just returned.

## `coroom-audio` pipewire::stream::cycle_timing

`pw_stream_get_nsec` has no wrapper in `pipewire-rs`. `stream` is the stream of this callback,
alive during the call; the function only reads the system monotonic clock (the `pw_time`
documentation itself points to it to compare with `pw_time.now`) and is safe on the real-time
thread.

## `coroom-audio` wasapi::clock::stream_latency

`wasapi` does not wrap `GetStreamLatency`. `as_iaudioclient` is the live COM interface of `client`,
already initialised (it is only called after `initialize_client`); `GetStreamLatency` only writes
its result.

## `coroom-audio` wasapi::devices::process_image (OpenProcess)

Win32 without a safe wrapper. `OpenProcess` takes no pointers; the returned handle is closed
below on every path.

## `coroom-audio` wasapi::devices::process_image (QueryFullProcessImageNameW)

`buffer` is valid with a capacity of `len` u16; the function writes at most `len` characters and
leaves in `len` the number written (without the NUL).

## `coroom-audio` wasapi::devices::process_image (CloseHandle)

`process` is a handle opened by `OpenProcess` and is not used afterwards.

## `coroom-audio` wasapi::sessions::AppSessions::sessions

COM without a wrapper in `wasapi` (`IsSystemSoundsSession`). The calls run with COM initialised on
this thread; the returned interfaces are reference-counted pointers that `windows` releases when
dropped, and the string from `GetDisplayName` is freed with `CoTaskMemFree` after it is copied.

## `coroom-audio` wasapi::sessions::parent_pids (CreateToolhelp32Snapshot)

Win32 without a safe wrapper. No input pointers; the handle is closed below.

## `coroom-audio` wasapi::sessions::parent_pids (Process32FirstW, Process32NextW)

`entry` is local with `dwSize` set, as both functions require, and they write into it; `snapshot`
is valid until `CloseHandle`, which is called once at the end.

## `coroom-audio` aaudio::stream::Owned (Send)

An `AAudioStream` is not tied to the thread that opened it: AAudio allows its calls from any thread
as long as they are not concurrent, and this one is used only by its owner (the session thread or
the voice thread). The callback receives its own borrowed pointer to the same stream, which AAudio
documents as safe against `requestStop` and the owner's getters. The callback boxes it holds are
already `Send`. `ndk` only makes it `!Send` because of the `NonNull`.

## `coroom-audio` aaudio::render::callback_bytes

AAudio passes the data callback a buffer of `num_frames` frames in the stream format (channels ×
bytes per sample: the `Granted` read from the same stream before starting it), valid and ours alone
until the callback returns. `len` is exactly that size, and the slice does not leave the callback.
A null pointer returns `None`.

## `coroom-audio` aaudio::recording::Recording::read_raw

`self.bytes` has room for `frames` frames in the stream format (it was sized with the `Granted` of
the same stream and `frames` is trimmed to what fits); the read is blocking and AAudio only writes
into it during the call.

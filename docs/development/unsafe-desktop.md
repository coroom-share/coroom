# Unsafe code: `coroom` (desktop app, non-UI modules)

## `coroom` update::windows_package::is_msix (GetCurrentPackageFullName)

With a null buffer, `GetCurrentPackageFullName` only writes into `length` (which lives for the whole
call) how long the name would be; it reads and writes nothing else. A packaged process answers that
the (null) buffer is too small, an unpackaged one `APPMODEL_ERROR_NO_PACKAGE`.

## `coroom` ui::avatars::fetch::pick_windows and ui::sound::pick::pick_windows (COM file dialog)

- `CoInitializeEx`: the thread is ours (`Backend::spawn` creates it for this job) and has no COM
  initialized; it is closed with `CoUninitialize` before returning.
- The dialog calls: COM calls on live objects of this thread; `title`, `filters` and the strings
  they point to live until the dialog closes, and the name `GetDisplayName` returns is copied and
  freed with `CoTaskMemFree` exactly once.
- `CoUninitialize`: pairs the `CoInitializeEx` above on the same thread, with every COM object
  already released (`dialog` and `item` left scope).

## `coroom` ui::system::registry (SystemParametersInfoW)

With `SPI_GETCLIENTAREAANIMATION`, `uiparam` is 0 and `pvparam` points to a `BOOL` it writes;
`enabled` lives in this frame until after the call.

## `coroom` ui::pacing::desktop_vblank (DwmGetCompositionTimingInfo, QueryPerformanceCounter, QueryPerformanceFrequency)

The three write only into the local variables they receive; the null window is what the API asks
for since Windows 8.1 (the desktop compositor's clock, not a window's).

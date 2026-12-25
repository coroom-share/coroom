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

## `coroom` clip::windows::clipboard (CreateWindowExW, DestroyWindow)

The window is message-only, of the system's `STATIC` class, with no parent, menu or data. `Window`
owns the handle and destroys it once, on the thread that made it (an `HWND` cannot be sent to
another), after the clipboard it opened is closed: `Clipboard` drops its fields in order. The rest
goes through `clipboard-win`, whose reads need the clipboard open and nobody else in it, which is
what this window is for.

## `coroom` clip::windows::dialog (COM file dialogs)

- `in_apartment`: the thread is a job's own and has no COM initialized; `CoUninitialize` pairs the
  `CoInitializeEx` that succeeded, on the same thread, once `work` has returned. Every COM object is
  a local of `work`; only paths leave it, or an error that may hold a COM object and is turned into
  text before `CoUninitialize`.
- The dialog calls: COM calls on live objects of this thread. The strings of the filter live in
  `shown` until the dialog closes; the name and the extension are only read during their call.
- `own_window`: the window in front may be anyone's, or none; it is the owner only if it belongs to
  this process, and `process` lives in this frame until after the call.
- `path_of`: the name `GetDisplayName` returns is copied and freed with `CoTaskMemFree` exactly
  once.

## `coroom` ui::system::registry (SystemParametersInfoW)

With `SPI_GETCLIENTAREAANIMATION`, `uiparam` is 0 and `pvparam` points to a `BOOL` it writes;
`enabled` lives in this frame until after the call.

## `coroom` ui::pacing::desktop_vblank (DwmGetCompositionTimingInfo, QueryPerformanceCounter, QueryPerformanceFrequency)

The three write only into the local variables they receive; the null window is what the API asks
for since Windows 8.1 (the desktop compositor's clock, not a window's).

## `coroom` clip::linux::foreign (Backend::from_foreign_display)

The pointer is the `wl_display` of `winit`'s connection, read from an `OwnedDisplayHandle`. The
backend borrows it: it has its own event queue and never closes the display. `clip::linux::Shared`
holds the handle, and with it the display, and whatever sends or reads through the backend holds
`Shared`, so the display outlives every use. The worker is joined before the window is destroyed.
The backend itself is never dropped (an offer still in flight when its queue goes would abort the
process); its memory stays behind and nobody touches it again. When the compositor has no data
device manager both are dropped while the window still holds the display.

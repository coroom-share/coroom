# coroom desktop: `clip::drops`

## overview

Files dragged over the window and dropped on it, from the events winit sends (Windows).
Items carry no doc comments: documentation lives in this spec.

`Drops::of_window()` is the collector of the application's window. On Linux it takes nothing from
winit: winit 0.30 keeps the answer of a drag that only crossed the window and can hand that
earlier file over at the next drop, which would put a file the person never dropped in the tray.
Wayland has its own data device ([`clip-linux.md`](clip-linux.md)); under X11 nothing can be
dropped on the window, and a picture is attached with the button.

`Drops` turns the file events of the window into `DropEvent`: `window_event` gives `Entered` with
the first file over the window and `Left` when they leave, and collects the dropped ones; `flush`,
called when the event loop is about to wait, returns them together in `Dropped`, since each file of
a drop comes in its own event and none says it is the last. Every file is offered, whatever its type
or size.

- `Dropped` ends the drag: no `Left` follows. One can come just before, because letting go of the
  button may move the pointer first, so `Dropped` is taken whether or not the drag is still on.
- winit says nothing when a drop cannot be read, so a pointer that moves over the window also ends
  the drag. It does not move over it while files are being dragged.
- Whoever takes `Dropped` calls `load` at once, not when the message is sent: some files disappear
  right after the drop (Firefox deletes its temporary one half a second later, archive managers may
  not even wait).
- The whole window is the target, since winit gives no position, and a drop does not bring the
  window to the front.
- winit registers each window for drops with `OleInitialize`, which needs a single-threaded
  apartment: with COM started as multithreaded on the UI thread before the window, creating the
  window panics. Nothing does: audio starts COM on its own threads and on those of the jobs.
- Only files can be dropped. What has no file (a picture dragged from a browser based on Chromium,
  the contents of a ZIP folder, an attachment of a mail program) gives no event, and Windows shows
  that it is not allowed.

## tests

One entry per drag and one exit when it leaves without a drop, the files of a drop together, and a
drag that never says it ended.

# coroom desktop: clipboard, drops and file dialogs on Linux (`clip::linux`)

Items carry no doc comments: documentation lives in this spec. What the app sees is in
[`clip.md`](clip.md).

## one data device

- On Wayland a program may own **one** `wl_data_device` per seat: Mutter forgets the older one when
  a second is asked for and Hyprland only ever answers the first. `winit` 0.30 has none and `iced`'s
  clipboard brings its own, for text only. So `Device` serves text, images and drops, and
  `iced_winit` is built without its `wayland` feature.
- X11 keeps `iced`'s text clipboard, pastes no images and takes no drops: `winit` 0.30 keeps the
  answer of a drag that only crossed the window and can hand that file over at the next drop, so
  its file events are not used on Linux ([`clip-drops.md`](clip-drops.md)).
- `connect` opens the device on `winit`'s own connection (`foreign`, see
  [unsafe-desktop.md](../../development/unsafe-desktop.md)), before the window shows its first
  frame: Mutter and Weston tell a later one nothing until the focus changes. `None` on X11, and on a
  Wayland display without a data device manager, where nothing can be pasted or dropped.
- `Device::start` binds the manager and every seat. `Shared` is what the threads share: the seats,
  the jobs, the copied text, who hears the drops, the connection and the display; `State` is the
  dispatcher's view of it.
- Dropping `Device` stops and joins the worker, so it must go before the window. The connection made
  here is never dropped: destroying its queue while `winit` or Vulkan read the same socket aborts
  the process if an offer was in flight. The display is: once nothing uses it any more it closes,
  which takes the window off the screen and gives the clipboard back while the program finishes its
  work.

## threads (`worker`)

- The worker (`spawn`) dispatches the events of its queue, flushes, and sleeps in `poll` on the
  socket and an eventfd. `on_worker` hands it a `Job`, `nudge` wakes it. It never waits for the
  compositor, so stopping it is immediate. `busy` tells a full socket (tried again after `RETRY`,
  100 ms) from a lost one, which ends the worker.
- Requests that create or read may come from any thread; objects are destroyed only on the worker.
- What another program sends is read on threads of its own, except text pasted into a field, which
  `iced` asks for on the UI thread: that waits at most `READING` (1 s) and hands over at most `TEXT`
  (twice the longest chat message), since a field moves every later line for each line inserted.

## seats (`seat`)

`Seat` keeps the inputs a seat has now (`set_inputs`; capability bits unknown to this version are
ignored), the last serial (keyboard focus, key, modifiers, button or touch), the selection and the
drag. `used` moves the seat to the front: pasting reads the selection of the seat used last and
copying uses its newest serial. `add_seat`, `remove_seat` and `with_seat` follow the seats that come
and go; `leave` ends the drag of one.

## reading what is offered (`offer`, `pipe`, `kinds`)

Everything here comes from another program, which may be broken or hostile.

- `Offer` is a `wl_data_offer` with its `Details`: the kinds, whether the source knows actions and
  the action agreed. `Offer::read` asks for one kind and reads the pipe up to a size and a deadline,
  passing the size by at most one chunk so that the codec can say "too large". An empty answer, a
  pipe that never closes and a lost display give nothing, with the cause in the log.
- The pipe is read without blocking even after `poll` promised data: the other side can open the
  same pipe and take its bytes back.
- `among` looks up kinds by the tables, never in the order offered (Mutter reverses it), with or
  without `;name=`: `KEYS` (the file transfer portal), `LISTS` (`text/uri-list`), `PICTURES`
  (`application/octet-stream` first, the original file that browsers offer; then GIF, PNG, WebP,
  JPEG and BMP) and `TEXTS`. Names over `LONGEST_KIND` are passed over: repeating one could exceed
  the size of a message.
- `listed` keeps the local files of a list; web addresses are never fetched. `key` cuts a portal key
  at its first NUL and refuses one over 1 KiB: the bus closes the connection of whoever sends a NUL,
  a long key can be cut off half sent, and that connection also carries the screen share.
- What arrives is judged by its first bytes (`ADMITTED`), not by its label: Firefox answers
  `image/gif` with nothing, and older Qt sends a BMP under any image kind, which becomes
  `Offered::Rgba`. A bitmap may not unpack to more than three times `PIXELS` (40 MiB), which every
  uncompressed one within that size respects; a larger one is handed over as it came, to be refused
  as too large.

## pasting (`fetch`)

`pasted` prefers files, as long as one of them is an image, over image bytes, and has `PASTING` (30
s) for everything, opening the files included: a network folder that no longer answers is left
behind on its own thread. When text is offered too only files count, so the key pastes the text.
Every file named is handed over, also the ones that cannot be opened, for the screen to say so;
pipes and devices are not. Files are named by the list and, if none of them opens, by the portal;
inside Flatpak the portal goes first, because there a listed path leads nowhere. Files may vanish
soon: Firefox deletes the image it lets drag after five minutes, and the portal's documents end with
the session.

## dropping (`drag`)

- `Drag::entered` accepts the best of `wanted`, or refuses (`answer`). `moved` repeats the answer,
  at most every `SPACING` (150 ms): Mutter lets a late answer from an X11 window crossed before
  overwrite ours, and each repetition reaches the source, which loses its connection if it is busy
  and gets a thousand per second. The first movement shows the drag (`Entered`), not the entry:
  Hyprland announces one more entry after a drop, without an end.
- `judged` takes the acceptance back while the compositor grants no action, and gives it again when
  it does; otherwise KWin 5.27 delivers a drop whose source never hears the end.
- `Drag::dropped` tells `Left` at once and reads (`dropped` takes any file; `DROPPING`, 10 s, for
  everything). Then the worker ends the drag, also when nothing could be read, and `Dropped` is
  told. The end is the answer once more and `finish` in the same breath, if the source and the
  compositor `agreed` on copying or moving; without that repetition Mutter can turn the copy into a
  move, and the source deletes its file, or close the window with a protocol error. A source that
  knows no actions is finished too, or Hyprland holds the pointer until that program ends. In any
  other case the offer is only destroyed, because `finish` would be an error. `Drag::left` ends a
  drag that goes away.

## copying (`source`)

`write_text` offers `TEXTS`, and every copy of ours still alive hands over the newest text: Mutter
and Weston silently ignore a second copy with the same serial. It is written to whoever pastes on a
thread of its own, also when the reader gave a pipe that does not block. `read_text` returns text
with `\n` line ends. `pictures` is what `paste` runs; `flush` sends what is queued, with an error
when the display is lost.

## portals (`portal`)

- `portal::files` trades a key for paths with `FileTransfer`, before the drag ends, when the source
  may withdraw the key.
- `pick` chooses several images and `save` asks where to save, both with `FileChooser`. `chosen`
  reads the answer: cancelling and closing the dialog (GTK reports
  it as "other") are silent. Any other failure goes to the log: `pick` then gives nothing, and
  `save` its reason.
- `save` offers a filter with the extension of the suggested name, which makes KDE add it when it is
  missing, and never changes the name that comes back: in the sandbox any other name would land in a
  hidden file.
- `portal::write` writes a draft next to the target, waits until it is stored and renames it, so a
  failed save keeps the old file: network folders report a full disk only then. It follows a link
  and keeps the permissions of the file it replaces. In a folder where no file may be made it writes
  in place.
- `FileTransfer` needs xdg-desktop-portal 1.6 and `FileChooser` any version. Flatpak lets every app
  call the portals: no permission is added.

## limits

- Sway gives no drops from X11 programs to Wayland windows, and Mutter 46 delivers those from Qt
  programs under X11 without any data (an empty `Dropped`).
- If the portal ends while its dialog is open, `pick` and `save` never return.
- If the window closes while a silent program is being read, the display closes when that read ends.

Tests: `clip::linux::tests`, against a compositor inside the test (`tests/fake.rs`) that offers,
drops, stays silent, refuses and hangs up.

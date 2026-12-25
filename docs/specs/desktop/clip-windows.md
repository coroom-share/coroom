# coroom desktop: `clip` on Windows

## overview

The Windows side of `clip` (`clip.md`): pictures pasted from the clipboard and the dialogs that open
and save them (dropped files: `clip-drops.md`). Items carry no doc comments: documentation lives in
this spec. `contents` is platform neutral and tested everywhere, though only Windows ships it; the
native part is `windows` (`clipboard`, `dialog`), with its invariants in
`docs/development/unsafe-desktop.md`. `paste`, `pick` and `save` are `async` as on every system, but
here they block until they are done: each runs on the thread of its own job, never on the UI thread
nor on a runtime that has anything else to do.

## what a paste offers (`contents`)

`offered` asks a clipboard (`Contents`: `files`, `writing`, and `copies` of a `Format` in the order
to try them) and returns one source, the first of these:

1. **Copied files**, all of them, if one is a picture by its extension (`png`, `jpg`, `jpeg`,
   `jfif`, `webp`, `gif`). The file is the original: a picture next to it is a rendering of it.
2. **Nothing, if writing was copied**: text with a letter or a digit that comes with rich text. The
   cells of a sheet carry a picture of themselves, and whoever copies them does not mean the
   picture. Browsers and screenshots put no rich text next to a picture.
3. **`Format::Gif`**, only with two or more images: a still one is a rendering, worse than the PNG.
4. **`Format::Png`**, up to `SOURCE_MAX_BYTES` (40 MiB).
5. **`Format::Bitmap`**, converted to RGBA.
6. **Copied files that are not pictures**, so that the person is told so instead of nothing.

Data that cannot be used gives way to the next one and leaves a log line with its size and its first
20 bytes, which are header. Encoded data keeps its bytes. A file is only its path: `load` finds out
whether it can be read and what it is. What has no path (a photo still on a phone, in a ZIP folder
or in a mail) pastes nothing. A GIF only moves when it is copied as a file: browsers copy the frame
on the screen.

**Bitmaps** (`contents::dib`): a header of 40 bytes or more, 1, 4, 8, 16, 24 or 32 bits, palettes
and colour masks, rows from the bottom unless the height is negative, at most 64 Mi pixels (a 5K
screenshot has 14). Compressed or cut ones are refused.

- The fourth byte counts as transparency only when the header has a mask for it and some pixel uses
  it; otherwise it is undefined and the picture is opaque.
- Windows and some programs repeat the three colour masks after a long header that already has them,
  others do not, and no field says which. They are skipped when they are the same as the header's
  and the picture still fits after them.
- Alt+Print Screen places a device bitmap and Windows derives the rest from it. If some program asks
  for `CF_DIBV5` first, Windows builds `CF_DIB` from that one badly: the masks twice after the short
  header, and the last three pixels missing. Such a `CF_DIB` is refused and `CF_DIBV5` is read. For
  the same reason `CF_DIB` is asked for first here: the other order would leave the bad one to every
  other program.

`image` can read bitmaps, but it takes the repeated masks for granted and ignores the transparency
Chromium declares.

## the clipboard (`windows::clipboard`)

`Clipboard` is the open clipboard (`clipboard-win`, which the text field already uses), closed when
dropped. It is opened with a window of its own: Windows tells who has the clipboard by the window,
so without one everybody else without one gets in too, the app's own text fields included, and what
is being read is freed. While it is open nobody else gets in, so it only copies the bytes, and a
bitmap is converted once it is closed. Another program may have it open: opening is tried for at
least half a second.

Of `CF_DIB` and `CF_DIBV5` the one its owner placed is read first, and it is told by the order in
which Windows lists them (`CF_DIBV5` before `CF_DIB` and `CF_BITMAP`): derived ones lose the
transparency. With Firefox's own format (`application/x-moz-nativeimage`) on the clipboard its files
are not asked for: some versions promise one, and would download the picture again to write it.

## the dialogs (`windows::dialog`)

`pick` opens several pictures (the person can type any name, so what it returns may be something
else). `save` asks where to write one, with the suggested name, where the characters Windows does
not allow (and `%`, which it would expand) become dashes, and its extension as the only type;
Windows adds the extension when it is missing and asks before replacing a file. The bytes go exactly
to the path the dialog returns. Closing either without choosing is not an error: `pick` is empty and
`save` is `None`. An error is the system's text with its code, for the log: `save` returns it and
`pick` writes it there and is empty. Each dialog runs in a single-threaded COM apartment of the
job's thread and belongs to the app's window when that one is in front, which takes no keys or
clicks until the dialog closes but keeps drawing and running.

## tests

`contents`: the order of the sources, writing next to a picture, still and moving GIFs, and bitmaps
of every depth, both layouts of the masks, the damaged one, transparency, cut data and every byte of
a header changed. `windows` (only there): one test fills the system's clipboard with each case, a
device bitmap included, pastes it, and checks that nobody gets in meanwhile; it replaces what the
clipboard had. `pick` and `save` have none: they open an interactive dialog.

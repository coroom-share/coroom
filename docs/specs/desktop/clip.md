# coroom desktop: `clip`

## overview

Where a picture for the chat comes from, and where one goes when the user saves it: the clipboard,
a file dialog, and what is dropped on the window. No UI and no decoding here: this module hands
over what the system offers, and `coroom_session::codec::picture` turns it into the picture that
is sent (`prepare`, `prepare_rgba`), with its limits. Items carry no doc comments: documentation
lives in this spec.

The front is the same on every system; each system's part lives in its own file (`clip/linux.rs`,
`clip/windows.rs`) and nothing outside them depends on the system. Nothing here ever fetches a
link: a dropped or pasted address is not a picture.

| Item | Description |
|---|---|
| `Offered` | One thing the system offered: `File(path)` (a file to read), `Encoded(bytes)` (an encoded picture as it was on the clipboard, for `prepare`), `Rgba { width, height, data }` (raw pixels, straight alpha, no padding, for `prepare_rgba`). |
| `DropEvent` | What happens with something dragged over the window: `Entered` (it carries something the chat could take), `Left`, `Dropped(Vec<Offered>)`. |
| `LoadError` | Why something offered is not a picture to send: `Unreadable(reason)` (the file cannot be read), `Picture(PictureError)` (not a picture Coroom takes, too large or damaged). `Display` is the text for the log and the command line. |
| `read(offered)` | A file becomes the `Encoded` bytes it holds; anything else stays as it is. Only a regular file is read (a folder, a device or a pipe is `Unreadable` without being opened), and at most one byte past `SOURCE_MAX_BYTES`, so a huge file is refused without loading the rest. It may take as long as the disk or the network does. |
| `load(offered)` | Turns one offered thing into the prepared `Picture`, reading it first when it is still a file. CPU heavy: off the UI thread. |
| `paste()` | What the clipboard holds that could be a picture, best form first; empty when there is none. The chat takes every file, or only the first form of anything else. |
| `window::Clipboard` | The window's clipboard for the widgets (text) and, on Wayland, the source of its drops: `connect(window, display, drops)`. It keeps the window alive until its worker has ended. |
| `window::Listener` | Who hears those drops, from any thread; a transfer still running may call it after the window has closed. |
| `pick()` | Lets the user choose picture files with the system's dialog; empty when cancelled. |
| `save(suggested_name, bytes)` | Asks where with the system's dialog and writes the file: `Ok(Some(path))` written, `Ok(None)` cancelled, `Err(reason)` could not be written. |

All three are `async` and may take as long as the user does: they run as effects, never on the UI
thread.

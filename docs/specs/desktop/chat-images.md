# coroom desktop: images in the room chat (`ui::screens::chat::pictures`)

## overview

Images in the chat of [`chat.md`](chat.md), for host and guest: the tray above the editor, the
picture inside a bubble, the viewer and animated GIFs. Items carry no doc comments: documentation
lives in this spec.

- An image reaches the tray with the attach button, with `Ctrl+V` in the editor or by dropping a
  file on the window; up to `TRAY_MAX` wait there. Sending posts each one as its own message and
  the text goes with the first.
- One's own image shows at once as a local bubble with its progress, after the messages; when the
  host sends it back it becomes the message. Someone else's shows a blurred preview of its size
  until it arrives, so the list never jumps.
- Nothing is decoded on the window's thread: every step that touches an encoded image is a
  `PictureJob` that a thread of the backend answers with a `PictureMsg`.
- The game comes first: an animation plays only while it is on screen and the window has the focus
  of the desktop (a hidden window is not reported everywhere, a lost focus is). In the list it also
  stops while the game has the keyboard (as every other movement of the interface) and with reduced
  motion; opening it in the viewer is asking for it.
- How they play and are measured and drawn, and the viewer:
  [`chat-images-view.md`](chat-images-view.md).
- Words only when something fails: under the picture, over it in the viewer, or under the editor. A
  failure nobody could see there (a file not saved, an image not sent with the chat closed) is a
  toast.

## other parts (`parts.rs`)

The only file that opens images, and where the types of the session, the codec and `clip` come in:

- `Still { width, height, handle, small, allocation }`: decoded pixels ready to draw, made with
  `Still::from_rgba`; `bytes()`: their size. What is transparent gets the mid grey the previews have
  behind, on which black and white both read: over the bubble or the veil of the viewer a dark
  drawing would vanish. `Still::thumb` also makes `small`, a copy averaged down to 128 px, which
  `for_tile(side, density)` hands out for the tiles and the notices when it is enough for the screen
  (reducing the thumbnail that much in one go leaves jagged lines). `allocation` keeps a big one in
  graphics memory while it lives.
- `decode(bytes, side)`: an encoded image with its longest side at most `side`; `thumb`, the same
  with its small copy. `blurred(preview)`: the placeholder of a preview.
- `Film`: an animation decoded frame by frame: `Film::open(bytes, side)`, `next_frame()`.
  `is_animated(picture)`: whether a received picture is an animation.

## model (`model.rs`, `job.rs`, `update.rs`)

- `Attachment { ticket, ready }`: an image in the tray, `None` while it is prepared. A ticket names
  it until it has an id, and never repeats, not even in another room: a late answer finds nobody.
  `Ready { picture, still }`: the prepared image and its thumbnail (`Ready::is_animated`).
- `Outgoing { ticket, place, id, ready, text, pieces, clock, failed }`: an image on its way;
  `failed` is the sentence to show and `place` where it stayed in the list since then.
- `Asked<T>`: something a job brings: not asked, pending, here (`Asked::here`) or failed, so it is
  asked once.
- `Seen { picture, state, expected, blur, still, place }`: what is known of a received image: its
  session state, whether it comes without a click, the blurred preview, the thumbnail and the id of
  its box in the list. `Seen::new`; `Seen::face()`: the best there is to draw. `Seen::trouble()`:
  why it cannot be shown, as `Trouble::{Broken, NotLoaded, Gone}`: what came is not the announced
  image or cannot be decoded (the preview stays with "Could not load" and nothing to retry), it did
  not arrive ("Retry"), or the host no longer has it. `Seen::on_click()`: what a click asks for:
  open the one that is here, download the one that waits (one already in the queue goes first),
  nothing otherwise.
- `PictureJob`: `Paste` and `Pick` (each with a ticket: the answer of a room that ended finds
  nobody), `Prepare(Vec<Source>)`, `Send(Vec<Parcel>)`, `Cancel`, `Fetch`, `Blur`, `Decode` and
  `Play` (for a `Spot` and a side), `Upload` (the window puts a big image in graphics memory) and
  `Save`. `Source` (a ticket and what was offered) compares by ticket and `Parcel` (ticket, picture
  and text) by ticket and text. `prepare(source, notify)`, each on its own thread: `clip::read`
  first and then `clip::load`, one image at a time in the whole app (a photo decoded takes hundreds
  of MB), so a file that does not answer holds no other. `play(id, spot, side, bytes, notify)`:
  hands over the queue and fills it until nobody reads.
- `PictureMsg`: what the views and the jobs say: attach, paste, pasted, nothing to paste, text (what
  the clipboard had instead), picked, drag, prepared, detach, posted, cancelled, retry, discard, in
  sight, fetch, blurred, decoded, missing, known, reel, rolled, uploaded, open, step, close, save,
  saved. `update_pictures(app, msg)` handles them.

## tray (`tray.rs`, `paste.rs`)

- `accepts(app)`: images can be attached (in a room and with its keys). `pick(app)` opens the file
  chooser, one at a time (the button is off until it answers, `Pictures::can_pick`), and `picked`
  brings its answer; closed without choosing, the editor gets the focus back. `prepare_text(err)`:
  the sentence of each `LoadError`.
- `drag(app, event)`: each `DropEvent` of the system, as `PictureMsg::Drag`, the only way in
  whatever system says it. The drop target shows while a file is over the window with the chat in
  view. `Dropped` is taken with or without the others before it, and brings the window to the front
  (`Effect::FocusWindow`): the keyboard was in the program the file came from. Dropped with the chat
  closed, the chat opens with the image in the tray: nothing leaves alone.
- `attach(app, offered)`: what was chosen or dropped: the editor gets the focus, opening the chat if
  it was closed. `fill(app, offered)`: takes as many as fit and says when some did not. When one
  turns out not to be an image, the next that was left out takes its place (up to 20 are tried), so
  a mixed handful of files fills the tray. They are read at once, not when the message is sent: some
  files disappear right after. `prepared(app, ticket, ready)`: the image is ready, or it leaves the
  tray and the editor says why. `detach(app, ticket)`: removes one.
- `Ctrl+V` asks for an image first (`paste`, `pasted`); without one (`no_picture`) the window reads
  the text (`Effect::PasteText`) and `pasted_text` writes it, as always. An image that took too long
  says so when there is no text either and the message still waits for it. While one paste reads the
  clipboard another is ignored (a key held repeats it), for 3 s at most (`Pasting`). What is pasted
  never takes the focus: whoever pressed `Ctrl+V` had it, and may be back in the game when the
  clipboard answers.
- The clipboard, or a drop, may offer several forms of the same picture: only the first one, the
  best, is attached. Files are different pictures and all are.
- `Enter` before what it should take is there (an image being prepared, a paste on its way) keeps
  the message in the editor and `leave(app)` sends it when it is (`Pictures::send_later`). Writing,
  pasting or attaching something else meanwhile cancels that, and so does a text that comes back:
  nothing leaves that was not there. It also stays, with the reason, when an image does not come or
  does not fit. A second `Enter` does not wait for the clipboard.

## sending (`outgoing.rs`, `cancel.rs`)

- `send_pictures(app, text)`: empties the tray and the editor into `Outgoing` items.
- `State::listed(hidden)`: the list as it is drawn, `Listed::{Entry, Outgoing}`. What is on its way
  goes last, in the order it was sent, which is where it will be when it arrives. One that failed
  stays there while something sent before it is still on its way; then it takes its place
  (`State::settle`) and later messages go under it. After a history the failed ones go last
  (`State::requeue_outgoing`).
- Sending or retrying goes to the end of the list (`Effect::ChatToEnd`, `to_the_end`), also with a
  text: what was just sent is in view.
- `posted(app, ticket, result)`: the session gave it an id or refused it (too fast, for example:
  that sentence shows under the image). `follow`: a later failure. `tell_unsent`: a failure with the
  chat out of view is said in a toast, once. `echoed`: the message came back: the local bubble goes
  and its thumbnail stays with the message, in whatever order both answers arrive.
- `retry(app, ticket)`: sends it again (with a new id), after everything else.
- `discard(app, ticket)`: the cross while it travels and "Remove" when it failed. One on its way is
  cancelled in the session, as soon as it has an id, and the bubble waits for the answer:
  `cancelled(app, id, stopped)` takes it away and gives its text back to an empty editor, unless its
  message had already left; then the bubble stays until it comes back as the message.
- `Pictures::progress(outgoing)` and `fraction(done, total)`: how much has travelled, from 0 to 1.

## receiving (`looks.rs`, `state.rs`, `sight.rs`)

- `Pictures`: all of the above plus what is seen, on screen, playing and open.
  `Pictures::arrived(line, expected)`: a message with an image; one's own is ready from the start.
  `history(messages)`: replaces what was there; the newest `CHAT_IMAGE_AUTO_HISTORY` (8, the ones
  the session fetches) come alone and the rest on a click. `state(id, state)`: a session event, also
  for an image whose message has not come yet; a progress that comes after the message is ignored;
  it answers whether one's own image has just failed. `cleared()` (what is on its way stays),
  `forget(id)`, `emptied()`: chat cleared, a message dropped, another room.
- `Pictures::seen(id)`, `is_ready(id)`, `has_room()`: what the views ask. `preparing()`: something
  in the tray is not ready.
- What is on screen comes from the layout, not from the widgets announcing themselves (the list
  hands the state of a row to its neighbour when one arrives, so a picture pushed out would never
  say so). In every draw with pictures the window calls `in_sight(app, look)`, which runs `Sight`
  over the layout, an operation that notes the boxes the list shows, and answers with a message when
  they changed.
- `fetch(app, id)`: downloads one that waited for a click or failed. `missing(app, id, state)`: the
  session has no bytes for it and says how it is. A guest's oldest ones wait again, with the
  thumbnail they had, and a click downloads them (the one open in the viewer is downloaded alone);
  what the host let go of is gone. `PictureMsg::Known`: when it was asked for it was already there,
  or gone.
- `due(app)`: after every change, the jobs that are missing: the preview and the thumbnail of what
  is on screen or in the notices of the closed chat, the animations and the large image. Without
  images it costs a few checks. `drawn(app)`: the chat list is really drawn.
- At most `SEEN_STILLS` (48) thumbnails stay decoded, one's own included (`Pictures::develop`): the
  ones not seen or decoded for longest go first and are decoded again when they come back.

## tests

`chat/tests/pictures/*.rs`: the tray and `Ctrl+V`; sending, waiting, failing, retrying, cancelling
and the order of the list; receiving, history, clearing and the thumbnails kept; what a click does
in each state; what the real list shows as messages push it and going back to its end; the viewer
(what closes it, keyboard, order, sizes, saving); animations (delays, pauses, big frames, end of the
thread); measures; and the jobs with real files, one that does not answer among them.
`backend/tests/pictures.rs`: the jobs without a room, the clipboard and the save dialog. Scenes: the
`chat` unit (`14-chat-image*`) draws every state for guest and host.

# coroom desktop: how images look in the room chat (`ui::screens::chat::pictures`, `chat::view`)

## overview

The drawing side of [`chat-images.md`](chat-images.md): animated GIFs, the viewer, the sizes of
every picture and the views that put them on screen. The look is settled in
[`design-components.md`](../../development/design-components.md), "Images in the chat". Items carry
no doc comments: documentation lives in this spec. The tests are listed in `chat-images.md`.

## animations (`reels.rs`, `strip.rs`)

- `Spot::{Chat, Viewer}`: where it plays; each place has its own `Reel` (asked, running or stopped).
  The bubble plays at the thumbnail's size and the viewer at the animation's own.
- `Frames { shots, awaited }`: the bounded queue (`FRAMES_AHEAD`, 2) of `Shot { still, delay }` a
  thread fills. `Strip`: the queue, the frame on screen and the next one. The window changes frame
  when its delay ends (`next_frame(app)` wakes it up, `advance(app)` changes it) and drops the queue
  when the picture leaves the screen, which ends the thread.
- The window never polls: with the queue empty it marks `awaited`, and the thread says `Rolled` when
  the frame is there. A late frame does not make the next ones race.
- A frame from `UPLOAD_AT_ONCE` (2 MiB of pixels) is uploaded before its turn, while the previous
  one is on screen; the renderer would otherwise leave a hole on every change. If the renderer
  refuses it the animation stops (it does not say when the graphics memory is full: the previous
  frame stays).
- A paused animation keeps its frame.
- `Reel::frame()` and `Pictures::frame(id, spot)`: the frame to draw; an animation that cannot play
  shows its first frame: the thumbnail in the list, the large image in the viewer.

## viewer (`viewer.rs`, `large.rs`)

- `Viewer { id, saving, failed }`: the open image; `failed`: it cannot be shown large.
  `show_large(app, id)` opens it, takes the focus from the editor and downloads it if it was not
  here; `step(app, forward)`: previous and next, round, over `viewable(app)` (all but the ones no
  longer available or broken; the open one always counts, so there is a way on from it).
  `viewed_line(app)`: its message.
- It closes with its cross, a click outside the image, `Esc`, going to another page or tab of the
  panel, opening or closing the chat, attaching something and when its message goes.
- `Large { id, side, still }`: the image at the size it is shown (`ask_large`); a bigger window or a
  denser screen asks for a sharper one and keeps the old one meanwhile. From `UPLOAD_AT_ONCE` the
  window uploads it first (`enlarged`, `uploaded`), so the thumbnail stays until it can be drawn.
  What the viewer no longer waits for is dropped. The last `LARGES_KEPT` (3) stay while the viewer
  is open: `Pictures::large(id)`.
- `save(app)`: the system's save dialog with `State::file_name` (`coroom-20261015-210200.png`, by
  the time of the message; `-2`, `-3` for the ones sent in the same second; `extension(format)`).
  `saved(app, ok)`: only a failure is said.

## measures (`measure.rs`)

- `thumb_size(width, height)`: the box of the picture in the bubble, in its proportions: 232 px
  wide, or 150 when it is taller than wide, never enlarged, at least 64 px a side (the ring fits)
  and at most 300 tall, past which it is cropped. `whole_in(width, height, box)`: the size of a
  picture thinner than its box, which is shown whole in the middle.
- `thumb_side(width, height)`: the side to decode, for a screen at 200 % and always under
  `UPLOAD_AT_ONCE`, so it appears in the draw that asks for it. `exact_part(width, height, box)`:
  the part of that copy with two pixels for each one of the box: drawn from there every pixel
  averages the same four, and thin lines keep an even look.
- `viewer_stage(window)`: the room under the bar (`VIEWER_BAR`, 64) and above the margin
  (`VIEWER_BOTTOM`, 28). `fitted(width, height, stage)`: the whole image inside it, enlarged at most
  twice. `viewer_side(width, height, stage, density)`: the side to decode for it.
- `own_size(width, height, shown, density)`: a copy made for that size is drawn pixel by pixel,
  without its odd last column and row, instead of stretched by one, which would blur the middle.

## views (`view/`)

- `received` and `unsent` (`picture.rs`): the picture of a message and of one on its way (at 45 %).
  `face`: the pixels in their box with the control radius, a thin one whole over a backdrop, or the
  empty backdrop. `tile`: a square one, for the tray and `notice_thumb`, the 44 px one of a notice
  of the closed chat.
- `cover.rs`: `disc`, the dark round button in the middle: the progress ring (with a cross to cancel
  while sending) or an arrow when it waits for a click, dark in any theme; none when the thumbnail
  is there. `sentence`: icon and words, also for the errors under the editor. `problem`: a sentence
  and its actions, which go together to the next line when they do not fit beside it;
  `trouble_note`: what a `Trouble` says.
- `tray.rs`: `attach_button` (its tooltip says why it is off), `tray` (64 px tiles with a cross and
  "GIF" on animations; always a slot, so the editor keeps its focus when it empties) and
  `drop_layer`.
- `viewer(app)` (`viewer.rs`): over the whole window, always dark: who, when, "Save", close,
  previous and next, and the image in the middle. The ring or the sentence go over the whole room of
  the image, so a thin one does not cut them.

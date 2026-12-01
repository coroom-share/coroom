# Host cursor

The host cursor is never drawn into the captured image. Backends deliver it as data and the guest
draws it locally.

## PipeWire (Linux)

- The stream asks for cursor metadata with a size range: the default fits a 64 × 64 bitmap, the
  minimum a 1 × 1 bitmap and the maximum a `CURSOR_MAX_SIDE` × `CURSOR_MAX_SIDE` bitmap. A fixed
  64 × 64 size made compositors with larger cursors (scaled displays) leave the bitmap out, so the
  guest had no shape to draw.
- A buffer can carry only metadata: the cursor moved and the image did not change. Its cursor
  position and shape go to the session as a `CursorUpdate` through `Capturer::take_cursor`,
  without waiting for the next image.
- `Mailbox::take` with a timeout returns `None` as soon as a cursor update is pending, so the
  session forwards the cursor at once instead of at the next poll.

## Session

After every `next_frame_timeout`, the capture loop takes the pending `CursorUpdate`, stores the
position for the cursor sender and remembers the shape. Frames keep carrying the cursor state too.

## Tests

- `mailbox::cursor_tests::a_cursor_update_without_an_image_ends_the_wait_and_is_taken_once`
- `pipewire::cursor_meta_tests::the_cursor_metadata_accepts_shapes_up_to_the_largest_side_sent`

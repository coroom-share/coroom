# coroom-android: chat images

Part of [coroom-android](../android.md). What the chat needs to attach, send, show, open and save
images. Encoding, decoding and limits belong to the [codec](../codec/picture.md), transfer to the
[session](../session/chat-images.md); here lives the queue of what is attached, the images open on
screen and the conversions between both sides.

## Attaching and sending

1. The interface gives each picked image a key, never used again, reads the file (at most 40 MiB)
   and hands over its bytes. JPEG, PNG, WebP and GIF are prepared from them, so orientation and
   animation are handled in one place.
2. Anything else (HEIC, AVIF, a photo larger than the codec takes) answers `UNDECODED`: Android's
   `ImageDecoder` decodes the user's own file within 4 Mi pixels and 8192 px a side and its pixels
   are prepared. A GIF never goes that way: it would lose its animation without saying so. Files are
   read at the same time and prepared two at a time, so memory stays low and one that takes long
   does not hold the rest.
3. The prepared picture waits in the tray, at most `TRAY_MAX`, in the order of the keys: the order
   picked, whichever is ready first. One removed while it is prepared never gets in, and the
   interface sends nothing until every picked image is ready or removed. Sending empties the tray:
   each image is a message of its own and the text goes with the first.
4. Until its message comes back an image stays in the queue, drawn in the conversation: on its way,
   last, where its message will land; or failed with its reason, after what was sent before it and
   above what is said later. A failure with the chat closed, or under an open image, is also a
   notice. A failed one keeps its text: it is sent again under a new id or removed. An image
   remembers every id it travelled under: whichever message arrives, even that of an attempt given
   up for lost, takes it out of the queue and cancels the upload still in course.

The image shown has one id: its queue key while it has not travelled and the id of the message
afterwards, so what was decoded for the queue serves for the message that replaces it.

## Showing

Received bytes are only decoded in Rust, never by a platform decoder. An open image is a handle in
`Reels`: a still has one frame, an animation gives one after another for as long as it is open,
each decoded when it is asked for. Pixels cross with premultiplied alpha, as Android bitmaps keep
them. The interface opens an animation only while it is seen (not under the viewer, not in the
background) and, with system animations turned off, only in the viewer.

| Item | What it does | Test |
|---|---|---|
| `from_file(source)` | Prepares the bytes of a picked file; the `Failure` detail is `UNDECODED` when the platform should decode it | `images::tests::frames::what_rust_does_not_decode_goes_to_the_platform_except_animations` |
| `from_pixels(width, height, rgba)` | Prepares pixels with premultiplied alpha, made straight in place | same test |
| `UNDECODED`, `UNDECODED_CODE` | That detail and the `code` that goes with it (`image_undecoded`) | same as `from_file` |
| `TRAY_MAX` | 4 images waiting at a time | `images::tests::outbox::the_tray_holds_four_and_each_goes_as_its_own_message_with_the_text_first` |
| `Outbox` | The queue, in order, each image with its key | same test |
| `Outbox::tray()` / `Outbox::add(key, picture)` | How many wait; leaves one more in its place by key, error when full; nothing under a removed key | same test; `images::tests::outbox::images_go_in_the_order_they_were_picked_whichever_is_ready_first` |
| `Outbox::send(text, now, send)` | Hands every waiting image to `send`; an error leaves that image failed with its sentence | same test |
| `Outbox::retry(key, now, send)` | Sends a failed image again; nothing for any other | `images::tests::outbox::an_image_that_fails_keeps_its_text_until_it_is_sent_again_or_removed` |
| `Outbox::remove(key)`, `Taken` | Takes an image out, or keeps it out if it was not there yet; `Taken` carries the upload to cancel, if there is one in course | same test |
| `Outbox::failed(id, state)` | Whether the queue changed because the image in course under that id failed | same test |
| `Outbox::arrived(id)` | Takes out the image any of whose attempts is that message; `None` when it is not from here | `images::tests::outbox::the_message_takes_the_place_of_the_image_on_its_way`, `images::tests::outbox::a_message_that_arrives_after_a_retry_still_clears_the_queue` |
| `Outbox::picture(shown_id)` | The picture behind the id the interface shows | `images::tests::outbox::an_image_is_found_by_the_id_the_interface_shows` |
| `Outbox::event()` | The whole queue as `chat_outbox` | `images::tests::view::the_interface_reads_these_fields` |
| `own_image`, `line_image`, `progress` | The `ChatImage` of a queued picture or of a chat line, and the `ImageProgress` of a session state | `images::tests::view::a_received_image_brings_its_blurred_preview`, `images::tests::view::progress_counts_only_while_something_travels` |
| `Reels`, `Opened` | The open images and what opening one returns: `handle`, `width`, `height` | `images::tests::frames::an_open_image_gives_its_frames_until_it_is_closed` |
| `Reels::still(bytes, max_side)` / `Reels::moving(bytes, max_side)` | Decodes one image; opens an animation with its first frame ready | same test |
| `Reels::next_into(handle, target)` / `Reels::close(handle)` | Writes the next frame and says how long it lasts; forgets the image | same test |
| `premultiply`, `straighten`, `argb` | RGBA to premultiplied (`false` if sizes differ), back in place, and to ARGB integers | `images::tests::frames::pixels_change_between_straight_and_premultiplied_alpha` |

| `App` item | What it does |
|---|---|
| `App::add_image(key, source)` / `App::add_pixels(key, width, height, rgba)` | Prepares and leaves in the tray; the JSON answer of a call |
| `App::open_image(id, max_side, moving)` / `App::next_frame(image, target)` / `App::close_image(image)` | An open image of the room; `None` when it is not here or does not decode |
| `App::image_bytes(id)` | The encoded file, to save it |

They are reached on the device through [jni.md](jni.md); without a room they answer the error of
`NOT_IN_ROOM` or `None` (`app::tests::more::images_need_a_room`).

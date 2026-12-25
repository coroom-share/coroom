# coroom-proto: control::chat::image, blob

## control::chat::image

A picture attached to a chat message: what travels inside the sealed `ChatEntry` (items re-exported
at `coroom_proto::control::*`). The picture itself never travels on the control stream: it goes
sealed on a stream of its own (`blob`), and the entry carries what a member needs to fetch it, open
it and reserve its place on screen before it arrives.

| Constant | Value | Meaning |
|---|---|---|
| `CHAT_IMAGE_ID_LEN` | 16 | bytes of an image identifier (random, chosen by whoever sends it) |
| `CHAT_IMAGE_KEY_LEN` | 32 | bytes of an image key (AES-256-GCM, one per image) |
| `CHAT_IMAGE_MAX_BYTES` | 2 MiB | max encoded size of a still picture |
| `CHAT_ANIMATION_MAX_BYTES` | 8 MiB | max encoded size of an animation |
| `CHAT_IMAGE_MAX_PIXELS` | 4 × 2²⁰ | max width × height of a still picture |
| `CHAT_ANIMATION_MAX_PIXELS` | 2 × 2²⁰ | max width × height of an animation's canvas |
| `CHAT_IMAGE_MAX_SIDE` | 8192 | max width and max height |
| `CHAT_PREVIEW_MAX_SIDE` | 16 | max width and max height of the preview |
| `CHAT_PREVIEW_MAX_BYTES` | 768 | the largest preview: 16 × 16 pixels of RGB8 |
| `CHAT_IMAGE_ENTRY_MAX_BYTES` | id + key + preview + 24 | max encoded `ChatImage`: its three byte fields and the `postcard` bound for the rest |

- `ChatImageFormat { Jpeg, Png, Gif }`: container of the picture as it travels. A still picture is
  JPEG or PNG; an animation is always GIF. WebP is not on the wire: its decoder allocates by an
  inner size that no limit bounds (`docs/specs/codec/picture.md`).
  - `ALL`: the three formats, in wire order.
  - `animated()`: only `Gif`. `max_bytes()` and `max_pixels()`: the animation limits for `Gif`, the
    still ones otherwise.
  - `extension()`: `jpg`, `png`, `gif` (file name suggested when saving).
  - `Display`: `JPEG`, `PNG`, `GIF`.
- `ChatImage { id, key, format, width, height, sealed_len, preview_width, preview_height, preview }`:
  `id` names the blob that holds the picture; `key` opens it (the key travels only here, inside a
  sealed entry, so only room members ever have it); `width` and `height` are those of the picture
  (of the canvas, for an animation); `sealed_len` is the blob size, tag included; `preview` is
  `preview_width × preview_height` pixels of RGB8, row by row, shown blurred until the picture is
  there.
  - `within_limits()`: sides in `1..=CHAT_IMAGE_MAX_SIDE`; pixels within the format's limit;
    `sealed_len` above the tag and at most the format's byte limit plus the tag; preview sides in
    `1..=CHAT_PREVIEW_MAX_SIDE` and exactly `preview_width × preview_height × 3` preview bytes.
  - `Debug` prints neither the key nor the preview.
- Invariants (tested): the largest `ChatImage` fits in `CHAT_IMAGE_ENTRY_MAX_BYTES`; the largest
  `ChatEntry` with an image fits in `CHAT_ENTRY_MAX_BYTES`; the largest history, every entry with an
  image, fits in `CHAT_HISTORY_SEALED_MAX` and in one framed control message.

## blob

Frames that open the transfer of a sealed blob between a guest and the host. A blob stream is a
bidirectional QUIC stream of its own type (`coroom_transport::quic`, `STREAM_BLOB`), always opened
by the guest, so chat pictures never wait behind, nor delay, the control stream. After the type byte
the guest writes one `BlobRequest`, length-framed with `codec` and bounded by `BLOB_FRAME_MAX`, and
the host answers with one `BlobReply`, framed the same way:

| Request | Then | Reply |
|---|---|---|
| `Put { id, len }` | the guest writes exactly `len` bytes and finishes its side | `Stored`, or `Refused` (possibly before the bytes were read: the host stops reading) |
| `Get { id }` | the guest finishes its side | `Found { len }` followed by exactly `len` bytes, or `Refused` |

The server relay forwards these streams inside the peers' QUIC connection like the rest: it sees
their size and timing, never their contents (each blob is sealed with its own key).

| Constant | Value | Meaning |
|---|---|---|
| `BLOB_ID_LEN` | `CHAT_IMAGE_ID_LEN` | bytes of a blob identifier |
| `BLOB_MAX_LEN` | `CHAT_ANIMATION_MAX_BYTES + CHAT_TAG_LEN` | the largest blob: the largest animation plus its tag |
| `BLOB_FRAME_MAX` | 32 | max body of a `BlobRequest` or `BlobReply` frame (the largest is 22 bytes) |

- `BlobId = [u8; BLOB_ID_LEN]`.
- `BlobRequest { Put { id, len }, Get { id } }`; `within_limits()`: `len` in `1..=BLOB_MAX_LEN`.
- `BlobReply { Stored, Found { len }, Refused(BlobRefusal) }`; `within_limits()`: `len` in
  `1..=BLOB_MAX_LEN`.
- `BlobRefusal`, with its `Display` sentence:

| Variant | Sentence | When |
|---|---|---|
| `NotAllowed` | not allowed yet | whoever asks is not a member of the room (yet) |
| `TooLarge` | it is too large | `len` is zero or above `BLOB_MAX_LEN` |
| `Busy` | too many transfers at once | the guest already has its share of streams open |
| `Full` | too many uploads waiting for their message | the guest has uploads no chat message has claimed |
| `Unknown` | it is no longer available | no such blob: its message left the history, or the chat was cleared |
| `Duplicate` | that identifier is already in use | an upload names an identifier the host already knows |

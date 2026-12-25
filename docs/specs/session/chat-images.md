# coroom-session: remote::chat::image, remote::host::blob, remote::host::chat_image, remote::guest::images, remote::guest::upload, remote::session::images

## remote::chat::image

Pictures in the room chat: one per message, with or without text; still pictures (JPEG, PNG) and
animations (GIF). The picture never travels on the control stream. Whoever sends it seals it
with a fresh key (`coroom_crypto::chat::seal_image`) and the key travels inside the sealed chat
message (`coroom_proto::control::ChatImage`), so the host stores and the relay forwards bytes only
room members can open, exactly as with the text.

- **Sending (guest)**: the picture goes up first, on a blob stream (`BlobRequest::Put`), and the
  chat message follows on the control stream once the host answered `Stored`. Uploads go one at a
  time, each waiting for the echo of its message, so several pictures sent together arrive in
  order and never exceed what the host lets one guest hold.
- **Host**: keeps an upload until its message claims it (by guest and identifier). It then checks
  that the size is the announced one, that it opens with the message's key and that its header
  says the announced kind and dimensions, stores it still sealed and forwards the message. The
  host writes its own pictures straight to the store. The host is a room member: it shows
  pictures by opening them from the store, with no second copy.
- **Receiving (guest)**: learns of a picture from its message and fetches it (`BlobRequest::Get`),
  one download at a time. Live messages are fetched at once; of a history, only the newest
  `CHAT_IMAGE_AUTO_HISTORY`, the rest on request (`RemoteSession::fetch_chat_image`). What arrives
  must be the announced size, open with the key and be the announced kind and dimensions.
- **Lifetime**: a picture lives as long as its message. The host drops it when the message leaves
  the last `CHAT_HISTORY_MAX`, when the chat is cleared, or when the store is full (oldest first);
  everything is in memory and ends with the room. A new history replaces what a guest knew.
- **Pace**: every transfer goes through a `BulkPacer` per connection and direction, with a ceiling
  that follows what video is using (`remote::chat::image::pace`), so sending a picture does not
  disturb the game stream.

| Constant | Value | Meaning |
|---|---|---|
| `CHAT_IMAGE_RATE` | 8 | pictures per person per window |
| `CHAT_IMAGE_RATE_BYTES` | 32 MiB | bytes of pictures per person per window |
| `CHAT_IMAGE_RATE_WINDOW` | 60 s | window of both limits |
| `CHAT_IMAGE_HOST_STORE` | 64 MiB | sealed pictures the host keeps; the oldest go first (never the newest) |
| `CHAT_IMAGE_STORE` | 96 MiB | pictures a guest keeps; the oldest go back to "not downloaded" |
| `CHAT_IMAGE_UPLOADS_WAITING` | 2 | uploads of one guest in flight or not yet claimed by a message |
| `CHAT_IMAGE_UPLOAD_EXPIRY` | 60 s | an upload no message claims is dropped |
| `CHAT_IMAGE_AUTO_HISTORY` | 8 | pictures of a history fetched without asking, newest first |
| `CHAT_IMAGE_STREAMS` | 3 | blob streams the host serves at once per guest; more are refused (`Busy`) |
| `CHAT_IMAGE_STALL` | 20 s | a transfer with no data, or a request with no answer, for this long fails |
| `CHAT_IMAGE_UPLOAD_DEADLINE` | 600 s | the host gives one upload this long in total |
| `CHAT_IMAGE_PROGRESS_PERIOD` | 100 ms | least time between two progress events of one transfer |
| `CHAT_IMAGE_PACE_PERIOD` | 500 ms | how often the host refreshes a download's ceiling |

- `ChatImageFormat`: re-export of `coroom_proto::control::ChatImageFormat`.
- `ChatImageId([u8; 16])`: `Display` and `FromStr` are 32 lower-case hexadecimal digits
  (`ChatError::ImageInvalid` otherwise): how the command line names a picture.
- `ChatPreview { width, height, rgb }`: the tiny RGB8 preview that came with the message.
- `ChatPicture { id, format, width, height, bytes, preview }`: the picture of a `ChatLine`, known
  before any of it arrives. `bytes` is its encoded size. `label()`:
  `[image PNG 1280x720 88 KB 0101…]` (what the text log and the command line print).
- `ChatImageState`, reported by `SessionEvent::ChatImage { id, state }` and by
  `RemoteSession::chat_image_state`; `Display` in brackets:
  - `Sending { sent, total }` (own picture going up; "sending, 2 of 4 KB");
  - `Waiting` (known, not fetched: its turn has not come, it is an old one of a history, or the
    store let go of it; "not downloaded yet");
  - `Fetching { received, total }` ("receiving, 1 of 2 KB");
  - `Ready` (`RemoteSession::chat_image` returns its bytes; "ready");
  - `Failed(ChatImageFailure)`: `Send` ("failed, it could not be sent"), `Fetch` ("failed, it could
    not be received"; asking again retries), `Invalid` ("failed, what arrived is not the image that
    was announced");
  - `Gone` (the host no longer has it; "no longer available").
- `check_picture(&Picture) -> Result<(), ChatError>`: what `send_chat_image` requires of a prepared
  picture: at most the format's byte limit (`ImageTooLarge { bytes }`), dimensions and preview
  within `ChatImage::within_limits`, and bytes whose header says that very kind and those
  dimensions (`ImageInvalid`). The same header check (`coroom_codec::picture::probe`, which accepts
  only what `prepare` writes) is what the host and every guest apply to what arrives.

Crate-internal pieces, each with unit tests under `remote::chat::image::tests`:

- `rate::ImageRate`: one person's picture allowance. `check(now, bytes)` answers how long until
  both limits admit one more picture of that size; `try_record` also notes it. The host keeps one
  per guest (a message over the allowance is discarded with "the sender is sending too many
  images"); each client keeps its own and refuses before uploading (`ChatError::TooManyImages`).
- `vault::Vault` (host): uploads arriving (tied to their stream), uploads waiting for their message
  (`CHAT_IMAGE_UPLOAD_EXPIRY`), and the stored pictures, sealed, each with its key (zeroized).
  `admit` refuses an identifier already known (`Duplicate`) and a guest with
  `CHAT_IMAGE_UPLOADS_WAITING` uploads (`Full`); `keep` and `keep_only` say which pictures they let
  go of, and the host reports each as `Gone`.
- `shelf::Shelf` (guest): what is wanted, the download queue (one active), the opened pictures
  and the own pictures going out, which become `Ready` from memory when their message comes back.

## remote::chat::image::pace

- `image_ceiling_kbps(video_kbps, relay_cap_kbps) -> u32`: ceiling of the host's downloads to one
  guest. Without video (not sharing, or that guest paused it): `BULK_CEILING_KBPS`. With video: a
  quarter of that guest's video target, within `BULK_FLOOR_KBPS..=BULK_CEILING_KBPS`. Through the
  relay with a limit (`Some(cap)`, `cap > 0`), also at most what video and its repair
  (`MAX_REPAIR_RATIO`) leave free of four fifths of the limit, and never below
  `CHAT_IMAGE_RELAY_FLOOR_KBPS`: the relay drops what exceeds its limit, and a dropped packet of
  video costs more than a slower picture.
- `image_upload_ceiling_kbps(relay_cap_kbps) -> u32`: ceiling of a guest's uploads:
  `BULK_CEILING_KBPS` on a direct path; through the relay half its limit, within
  `CHAT_IMAGE_RELAY_FLOOR_KBPS..=BULK_CEILING_KBPS` (a guest sends little else that way).
- `CHAT_IMAGE_RELAY_FLOOR_KBPS` = 256: fits, with audio and voice, in the margin the relay allows
  above its limit (`BUCKET_EXTRA_KBPS`, `docs/specs/server/relay.md`), so a picture advances even
  while video uses the whole limit.

## remote::host::blob, remote::host::chat_image

- `blob_reader(ctx, guest, connection)` (spawned when a guest's connection is attached): takes the
  guest's blob streams, `CHAT_IMAGE_STREAMS` at a time. A request must arrive within
  `CHAT_IMAGE_STALL`; who is not a room member gets `NotAllowed`. `Put`: `TooLarge` or the vault's
  refusal, else reads the bytes (`CHAT_IMAGE_STALL` per piece, `CHAT_IMAGE_UPLOAD_DEADLINE` in
  all), holds them and answers `Stored`; an upload that ends early is forgotten. `Get`:
  `Found { len }` and the sealed bytes at the guest's pace, or `Unknown`.
- `take_upload`, `keep_own_image`, `image_posted` (on `HostCtx`): the checks and the store updates
  around posting a message. A message whose picture never arrived, is not the announced size, does
  not open or is not the announced picture is discarded like any other invalid message
  (`SessionEvent::ChatRejected`). A guest that leaves takes its unclaimed uploads with it.

## remote::guest::images, remote::guest::upload

- `fetch_images(core, connection)` (one task per connection to the host): fetches what the shelf
  queues. `Unknown` gives `Gone`; a wrong size, a key that does not open or another picture than
  announced give `Failed(Invalid)`; anything else `Failed(Fetch)`. If the connection closed, the
  picture goes back to the front of the queue for the next connection.
- `upload_image(core, upload, turn)` (one task per own picture): waits for its turn, uploads,
  sends the chat message, then waits for the echo up to `CHAT_ECHO_EXPIRY`. If the message rate
  has no room when the upload ends, the message waits, up to half of `CHAT_IMAGE_UPLOAD_EXPIRY`.
  Any failure gives `Failed(Send)`; the picture is not retried.
- `Turns` (`remote::chat::image::turn`): the queue that keeps own pictures in the order they were
  sent. `send_chat_image` takes a `Turn` before it starts the task; the task goes ahead when its
  turn is the oldest left, and the turn ends when the task does, also when it is cancelled.

## remote::session::images (`RemoteSession`)

- `send_chat_image(&Picture, text) -> Result<ChatImageId, SessionError>`: sends a prepared picture
  (`coroom_codec::picture`) with an optional caption (`validate_caption`). Checks, in order: the
  caption, `check_picture`, the session has not ended, keys and message rate, the picture
  allowance. Returns at once; progress and outcome come as `SessionEvent::ChatImage`, and the
  message itself as `SessionEvent::ChatMessage` like any other.
- `cancel_chat_image(id)`: stops an own upload and forgets it (no effect once its message left).
- `fetch_chat_image(id)` (guest): fetches a `Waiting` or failed picture next.
- `chat_image(id) -> Option<Arc<Vec<u8>>>`: the encoded picture once `Ready` (and an own one while
  it goes up). On the host each call opens it from the sealed store.
- `chat_image_state(id) -> Option<ChatImageState>`: `None` for a picture this chat does not know.

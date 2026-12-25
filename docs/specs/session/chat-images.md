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
  says the announced kind and dimensions (`open_announced`, off the network threads and outside
  every lock), stores it still sealed and forwards the message. The host writes its own pictures
  straight to the store. The host is a room member: it shows pictures by opening them from the
  store, with no second copy.
- **Identifiers**: an identifier names one picture for as long as the room lives. The host
  refuses an upload whose identifier was ever posted, also after the picture left the store, and
  a guest refuses a message whose picture has a known identifier with another key, kind or size,
  so nobody can put a picture under somebody else's message.
- **Receiving (guest)**: learns of a picture from its message and fetches it (`BlobRequest::Get`),
  one download at a time, in the order the messages came. Live messages are fetched at once; of
  a history, only the newest `CHAT_IMAGE_AUTO_HISTORY`, the rest on request
  (`RemoteSession::fetch_chat_image`). What arrives must be the announced size, open with the key
  and be the announced kind and dimensions. A download nobody wants any more (the chat was
  cleared, a new history came) stops at once.
- **Lifetime**: a picture lives as long as its message. The host drops it when the message leaves
  the last `CHAT_HISTORY_MAX`, when the chat is cleared, or when the store is full (oldest first);
  everything is in memory and ends with the room. A new history replaces what a guest knew.
- **Pace**: every transfer goes through a `BulkPacer` per connection and direction, with a ceiling
  that follows what video is using (`remote::chat::image::pace`), and the host's also yield while
  a video controller measures a queue (that guest's, or anybody's when that guest gets no video),
  so sending a picture does not disturb the game stream: on a link with nothing to spare the
  picture is what slows down.

| Constant | Value | Meaning |
|---|---|---|
| `CHAT_IMAGE_RATE` | 8 | pictures per person per window; the host counts by identity key, so leaving and joining again changes nothing |
| `CHAT_IMAGE_RATE_BYTES` | 32 MiB | sealed bytes of pictures per person per window |
| `CHAT_IMAGE_RATE_WINDOW` | 60 s | window of both limits |
| `CHAT_IMAGE_HOST_STORE` | 64 MiB | sealed pictures the host keeps; the oldest go first (never the newest) |
| `CHAT_IMAGE_STORE` | 96 MiB | pictures a guest keeps; those of the oldest messages go back to "not downloaded", whatever was fetched first |
| `CHAT_IMAGE_UPLOADS_WAITING` | 2 | uploads of one guest in flight or not yet claimed by a message; with both places taken, a new upload takes the place of the oldest finished one, and is refused (`Full`) only while both are still arriving |
| `CHAT_IMAGE_UPLOAD_EXPIRY` | 60 s | an upload no message claims is dropped (the host looks every 200 ms) |
| `CHAT_IMAGE_AUTO_HISTORY` | 8 | pictures of a history fetched without asking, newest first |
| `CHAT_IMAGE_STREAMS` | 3 | blob streams the host serves at once per guest; more are refused (`Busy`) |
| `CHAT_IMAGE_STALL` | 20 s | a transfer with no data, a request with no answer or an answer nobody reads, for this long, fails |
| `CHAT_IMAGE_TRANSFER_DEADLINE` | 900 s | the host gives one transfer, up or down, this long in total: more than the largest picture takes at `BULK_FLOOR_KBPS`, so a peer that takes one piece now and then cannot hold a picture for hours |
| `CHAT_IMAGE_PROGRESS_PERIOD` | 100 ms | least time between two progress events of one transfer (the one that says it is whole always goes) |
| `CHAT_IMAGE_PACE_PERIOD` | 100 ms | how often a transfer refreshes its ceiling (and the host, whether it yields): one step of the pacer |

- `ChatImageFormat`: re-export of `coroom_proto::control::ChatImageFormat`.
- `ChatImageId([u8; 16])`: `Display` is 32 lower-case hexadecimal digits and `FromStr` reads them
  in either case (`ChatError::ImageInvalid` otherwise): how the command line names a picture.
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

- `arrival::open_announced(image, sealed)`: the three checks of what arrives, on the host and on
  every guest: the announced size (`Mismatch::Size`), the key and identifier of the message
  (`Mismatch::Key`), the announced kind and dimensions (`Mismatch::Picture`).
- `rate::ImageRate`: one person's picture allowance, in sealed bytes. `check(now, bytes)` answers
  how long until both limits admit one more picture of that size; `try_record` also notes it. The
  host keeps one per identity key (dropped once nothing is left in its window, `is_idle`) and
  notes a picture when its message arrives (one over the allowance is discarded with "the sender
  is sending too many images"). Each client keeps its own and refuses before uploading
  (`ChatError::TooManyImages`): a picture on its way counts from `try_hold` until its message
  comes back, alone or in a history, and its minute starts then (`settle`), later than the
  host's, so a slow upload never makes the host count more than the client did; one that never
  left stops counting (`release`).
- `vault::Vault` (host): uploads arriving (tied to their stream), uploads waiting for their message
  (`CHAT_IMAGE_UPLOAD_EXPIRY`: `expire`, which `admit`, `hold`, `claim` and the host's tick call,
  so a message that comes later finds none), the stored pictures, sealed, each with its key
  (zeroized; `locked` hands both out to be opened outside the lock), and every identifier a
  message ever claimed or posted. `admit` refuses a size of zero or above `BLOB_MAX_LEN`
  (`TooLarge`), an identifier in use, claimed or posted (`Duplicate`) and a third upload while
  two are arriving (`Full`); `keep` and `keep_only` say which pictures they let go of, and the
  host reports each as `Gone`.
- `shelf::Shelf` (guest): what is wanted, the download queue (one active), the opened pictures
  and the own pictures going out, which become `Ready` from memory when their message comes back.
  `interrupted(id)` puts the picture being fetched back at the front if it is still wanted.

## remote::chat::image::pace

- `image_ceiling_kbps(video_kbps, relay_cap_kbps) -> u32`: ceiling of the host's downloads to one
  guest. Without video (not sharing, or that guest paused it): `BULK_CEILING_KBPS`. With video: a
  quarter of that guest's video target, within `BULK_FLOOR_KBPS..=BULK_CEILING_KBPS`. Through the
  relay with a limit (`Some(cap)`, `cap > 0`), also at most what video and its repair
  (`MAX_REPAIR_RATIO`) leave free of four fifths of the limit, and never below
  `CHAT_IMAGE_RELAY_FLOOR_KBPS`: the relay drops what exceeds its limit, and a dropped packet of
  video costs more than a slower picture.
- `image_upload_ceiling_kbps(video_kbps, relay_cap_kbps) -> u32`: ceiling of a guest's uploads.
  The same quarter of the video target the host told it (`TargetBitrate`), while the host shares
  and the guest has not paused video: a link that carries little video rarely has more to spare
  the other way, and what an upload delays there is the guest's input and its reports to the
  host. `BULK_CEILING_KBPS` otherwise. Through the relay also at most half its limit, within
  `CHAT_IMAGE_RELAY_FLOOR_KBPS..=BULK_CEILING_KBPS`.
- `CHAT_IMAGE_YIELD_QUEUE` = 5 ms: the host presses a guest's pacer (`BulkPacer::set_pressed`)
  while `MediaSender::queue_delay` of that guest is at least this, half of what makes video cut
  its own rate (`rate::QUEUE_THRESHOLD`): the picture backs off first.
- `room_video(watching) -> (video_kbps, queue)` (crate-internal): what the host's two rules above
  look at for one guest, out of every guest that is getting video. Its own target and queue if it
  is one of them; otherwise the lowest target and the longest queue of the others, so a guest
  that paused its video (or never had it) cannot take from the others what its own video would
  have made it leave. `(0, 0)` when nobody gets video.
- `CHAT_IMAGE_RELAY_FLOOR_KBPS` = 256: fits, with audio and voice, in the margin the relay allows
  above its limit (`BUCKET_EXTRA_KBPS`, `docs/specs/server/relay.md`), so a picture advances even
  while video uses the whole limit.

## remote::host::blob, remote::host::chat_image

- `blob_reader(ctx, guest, connection)` (spawned when a guest's connection is attached): takes the
  guest's blob streams, `CHAT_IMAGE_STREAMS` at a time. A request must arrive within
  `CHAT_IMAGE_STALL`; who is not a room member gets `NotAllowed`. `Put`: the vault's refusal, else
  reads the bytes (`CHAT_IMAGE_STALL` per piece, `CHAT_IMAGE_TRANSFER_DEADLINE` in
  all), holds them and answers `Stored`; an upload that ends early is forgotten. `Get`:
  `Found { len }` and the sealed bytes at the guest's pace, or `Unknown`. Every answer is written
  within `CHAT_IMAGE_STALL`, and a download within `CHAT_IMAGE_TRANSFER_DEADLINE` in all, or the
  stream is given up. Downloads are not counted: their pace is the limit.
- `take_upload`, `keep_image`, `image_posted` (on `HostCtx`): the checks and the store updates
  around posting a message. `take_upload` takes the upload the message names out of the waiting
  ones first, so a message that is then discarded (for its rate, or because its picture never
  arrived, is not the announced size, does not open or is not the announced picture) leaves
  nothing behind; it is discarded like any other invalid message
  (`SessionEvent::ChatRejected`). The picture is opened on a blocking thread, with no lock held:
  the guest's next control messages wait for it, nobody else does. A guest that leaves takes its
  unclaimed uploads with it.

## remote::guest::images, remote::guest::upload

- `fetch_images(core, connection)` (one task per connection to the host; it ends by itself when
  the connection closes): fetches what the shelf queues. `Unknown` gives `Gone`; a wrong size, a
  key that does not open or another picture than announced give `Failed(Invalid)`; anything else
  `Failed(Fetch)`. The picture is opened on a blocking thread. However the task ends (the
  connection closed, it was stopped), the picture it was fetching goes back to the front of the
  queue and the next connection's task is woken; one nobody wants any more is dropped mid-way.
- `upload_image(core, upload, turn)` (one task per own picture): waits for its turn, uploads,
  sends the chat message, then waits for the echo up to `CHAT_ECHO_EXPIRY`. If the message rate
  has no room when the upload ends, the message waits, up to half of `CHAT_IMAGE_UPLOAD_EXPIRY`.
  Any failure gives `Failed(Send)`; the picture is not retried. The message leaves and is marked
  as left under one lock with `cancel_chat_image`, so a picture is either cancelled or posted.
  However it ends, its hold on the allowance is settled or released.
- `Turns` (`remote::chat::image::turn`): the queue that keeps own pictures in the order they were
  sent. `send_chat_image` takes a `Turn` before it starts the task; the task goes ahead when its
  turn is the oldest left, and the turn ends when the task does, also when it is cancelled.

## remote::session::images (`RemoteSession`)

- `send_chat_image(&Picture, text) -> Result<ChatImageId, SessionError>`: sends a prepared picture
  (`coroom_codec::picture`) with an optional caption (`validate_caption`). Checks, in order: the
  caption, `check_picture`, the session has not ended, keys and message rate, the picture
  allowance. Returns at once; progress and outcome come as `SessionEvent::ChatImage`, and the
  message itself as `SessionEvent::ChatMessage` like any other.
- `cancel_chat_image(id) -> bool`: stops an own upload whose message has not left, or forgets an
  own picture that failed to be sent; `true` when it did either. Nothing changes once the message
  left (the picture is posted), nor on the host, whose pictures are posted at once.
- `fetch_chat_image(id) -> bool` (guest): puts a `Waiting` or failed picture of the chat next in
  the queue and announces it as `Waiting`, before any state of its download; `false` when there
  is nothing to ask for (here, arriving, own, or unknown).
- `chat_image(id) -> Option<Arc<Vec<u8>>>`: the encoded picture once `Ready` (and an own one while
  it goes up). On the host each call opens it from the sealed store.
- `chat_image_state(id) -> Option<ChatImageState>`: `None` for a picture this chat does not know.

# coroom-crypto: chat, chat::error, chat::key, chat::ring, chat::image

## chat

Room chat encryption with a group key of the MLS epoch. Chat travels on the control stream, which the relay forwards
(and could read), so each message is sealed end to end with a key only the epoch's members have.

- **Key**: `export_secret("coroom chat v1", epoch (u64 BE), 32)` of the MLS group (`RoomGroup::chat_key`), AES-256-GCM
  from `aws-lc-rs`. One per epoch: whoever leaves cannot derive the new epoch's key.
- **Nonce** (96 bits) = `sealer's MLS leaf (u32 BE) ‖ counter (u64 BE)`: unique as long as each sender's counter grows
  within the epoch, which `ChatRing::seal` guarantees (one counter per epoch, reset to 0 with the new key).
- **Associated data** = `epoch (u64 BE) ‖ kind` (`ChatKind`): a history cannot pose as a message or as the clear
  order, nor a seal of one epoch as another.
- **Anti-replay**: `ChatRing::open` only accepts, per epoch and leaf, counters greater than the last opened (the
  control stream is reliable and ordered) and records it only after authentication.
- **Kept epochs** (`CHAT_EPOCHS_KEPT` = 4): when someone joins, older epochs are kept (all their members are still in
  the room) for in-flight messages; when someone leaves, all are forgotten (`install` with `forget_older`), because
  the leaver knows them.

The key is a group key: it authenticates that some member of the epoch sealed it, not which one. In the star room
the host fixes author and time of each message (see `docs/development/security.md`).

| Item | Description |
|---|---|
| `CHAT_EXPORTER_LABEL` | `"coroom chat v1"`, MLS exporter label. |
| `CHAT_KEY_LENGTH` (32), `TAG_LEN` (16) | Key bytes; AES-GCM tag per seal. |
| `ChatKind` | `Message = 1`, `History = 2` (history for a joiner), `Clear = 3` (clear-chat order); goes in the AAD. |
| `chat_key_context(epoch)` | Exporter context: epoch u64 BE. |
| `chat_nonce(leaf, counter)` | `leaf (u32 BE) ‖ counter (u64 BE)`. |
| `chat_aad(epoch, kind)` | `epoch (u64 BE) ‖ kind` (9 bytes). |

## chat::error

`ChatCryptoError`: `UnknownEpoch(u64)` (commit not processed yet, or epoch forgotten), `NoKey` (nothing installed),
`StaleEpoch { epoch, newest }` (install not newer than newest), `Replayed { epoch, leaf, counter }` (counter already
seen or older), `Exhausted` (2⁶⁴ seals in the epoch), `Seal` (`aws-lc-rs` could not seal), `Corrupt` (authentication
failed: other key, kind, epoch or modified bytes).

## chat::key

`ChatKey`: one epoch's key (secret zeroized; `Debug` shows only the epoch).
- `new(epoch, secret)`: from the exporter's 32 bytes. `epoch()`.
- `seal(kind, sender_leaf, counter, plaintext)`: the nonce must be unique for this key; the caller guarantees it
  (`ChatRing::seal` does).
- `open(kind, sender_leaf, counter, ciphertext)`: opens with the same kind, leaf and counter; `Corrupt` if shorter
  than the tag or not authentic.

## chat::ring

- `Sealed { epoch, sender_leaf, counter, ciphertext }`: a seal plus what the opener needs (what travels in
  `proto::control::SealedChat`); `ciphertext` includes the tag.
- `ChatRing`: keys of the last epochs (oldest to newest), own next counter in the newest epoch, last opened counter
  per (epoch, leaf).
  - `install(key, forget_older)`: key must be newer than all installed (`StaleEpoch`). `forget_older` (someone left,
    or first key of a group just joined) drops all previous; otherwise keeps up to `CHAT_EPOCHS_KEPT`. Resets own
    counter; prunes replay state of dropped epochs.
  - `epoch()`, `epochs()`, `newest()`.
  - `seal(kind, own_leaf, plaintext)`: newest key, next counter; the counter only advances if sealing succeeded and
    never repeats (`NoKey`, `Exhausted`).
  - `open(kind, sealed)`: installed epoch only; counter must be new for that leaf; recorded only after success.

## chat::image

Sealing of a chat picture. A picture is too large for the control stream, so it travels apart, on
a blob stream the host stores and serves (`coroom_proto::blob`); the host of a star room and the
relay in the middle only ever hold it sealed with a key of its own, which travels inside the sealed
chat message (`coroom_proto::control::ChatImage`), so exactly the members who can read the message
can open the picture, and for as long as they keep the message.

- **Key and identifier**: 32 and 16 fresh random bytes per picture (`getrandom`). A key seals one
  picture and nothing else, so the nonce is fixed (96 zero bits): no (key, nonce) pair ever repeats.
- **Associated data** = `IMAGE_LABEL ‖ id`: a sealed picture cannot be served under another
  identifier, nor taken for anything else sealed with AES-256-GCM in coroom.
- The epoch chat key is not involved: a member that joins later opens the pictures of the history
  the host re-seals for it, and a member that leaves keeps only the keys of messages it already had.

| Item | Description |
|---|---|
| `IMAGE_LABEL` | `"coroom chat image v1"`, start of the associated data. |
| `IMAGE_ID_LENGTH` (16), `IMAGE_KEY_LENGTH` (32) | Identifier and key bytes. |
| `SealedImage { id, key, sealed }` | What sealing returns: `key` is zeroized on drop; `sealed` is the ciphertext with its tag (`TAG_LEN` more than the picture). `Debug` shows the identifier and the size only. |
| `image_aad(id)` | `IMAGE_LABEL ‖ id`. |
| `seal_image(plaintext)` | Draws identifier and key, seals. `ChatCryptoError::Seal` if the system has no randomness or `aws-lc-rs` cannot seal. |
| `open_image(key, id, sealed)` | The picture, or `ChatCryptoError::Corrupt`: shorter than the tag, another key or identifier, or modified bytes. |

# coroom-proto: codec

## codec

Length framing of `postcard` control and signalling messages. Each message travels on a reliable stream as `length (u32 BE) ‖ postcard(message)`; the length counts only the body and cannot exceed `MAX_MESSAGE_LEN`. No IO: `encode` produces bytes and `FrameBuffer` reassembles them from arbitrary chunks.

- `PREFIX_LEN` = 4; `MAX_MESSAGE_LEN` = 1 MiB (ample for an 8-member MLS `Welcome`).
- `CodecError`: `Postcard(String)` (not a valid postcard message of that type, including trailing bytes), `TooLarge(usize)` (announces or measures more than the max). English `Display`.
- `encode(message)`: body with length prefix. `encode_body(message)`: without prefix (a message body, or plaintext later encrypted), same cap. `decode(body)`: trailing bytes are an error.
- `body_len(prefix)`: announced length checked against `MAX_MESSAGE_LEN`; `body_len_within(prefix, max)`: against `min(max, MAX_MESSAGE_LEN)`.
- `FrameBuffer`: validates the prefix as soon as it arrives, before waiting for the body, so an oversized message errors without buffering any of it. `new()` (max `MAX_MESSAGE_LEN`), `with_max(max)` (rejects bodies over `max`, capped at `MAX_MESSAGE_LEN`; e.g. server signalling, which does not need the peers' MiB), `max()`, `extend`, `pending`, `next_body()` (body without prefix once complete), `next_message::<T>()` (decoded).

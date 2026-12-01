# coroom-proto: audio

## audio

Objects of the audio tracks: `Track::Audio` (game audio, from the host) and `Track::Voice` (each member's voice). Each object is a datagram with the usual `ObjectHeader` (`group` = `seq`, one object per group, no RaptorQ FEC: redundancy is Opus's own or the copies of `REDUNDANT`) whose payload is the sender's SFrame packet (`coroom_crypto::sframe`, with the track as metadata). The plaintext SFrame encrypts starts with the `AudioHeader` followed by the Opus frames:

| Bytes | Field |
|---|---|
| 0..4 | `seq` (u32 BE): packets sent by this sender on this track, without gaps |
| 4..8 | `capture_us` (u32 BE): capture of the first sample, µs on the **host clock** (low 32 bits, circular) |
| 8 | `frames`: 10 ms Opus frames in the packet (1 or 2) |
| 9 | `flags`: `DTX`, `FEC`, `DRED`, `REDUNDANT` |

With `REDUNDANT`, the Opus frames are preceded by copies of earlier packets of the same sender and track: a count byte (1 to `MAX_REDUNDANT`), one u16 BE length per copy, then the copies, newest first (copy `i`, from 1, is packet `seq − i`, with the same `frames` and `capture_us − i × frames × 10 ms`), then this packet's Opus frames. The initial design planned 8 bytes, but the fields (u32 + u32 + u8 + u8) add up to 10; the types are kept. With two frames, each is preceded by its length (u16 BE) except the last. Being inside the encryption authenticates the timestamp and sequence, and the host forwards a guest's voice to the others untouched (it does not need to read it to forward it).

- `AUDIO_HEADER_LEN` = 10; `MAX_FRAMES` = 2 (20 ms); `MAX_REDUNDANT` = 2 copies.
- `AudioHeaderError`: `Truncated(len)`, `BadFrames(n)` (0 or > `MAX_FRAMES`), `UnknownFlags(flags)`, `BadRedundancy` (count 0 or over `MAX_REDUNDANT`, a length 0 or past the end, nothing left for the packet itself). English `Display`.
- `AudioHeader { seq, capture_us, frames, flags }`. Flags: `DTX` 0b001 (sender stops after this packet — VAD silence or Opus DTX — so the receiver queue draining is not a loss), `FEC` 0b010 (in-band FEC / LBRR of the previous frame), `DRED` 0b100 (Opus 1.5+ deep redundancy), `REDUNDANT` 0b1000 (copies of earlier packets precede the frames), `KNOWN_FLAGS`. `write_to`, `to_bytes`, `parse(bytes)` → `(header, opus_frames)`, `is_dtx()`.
- `Redundant`: `([&[u8]; MAX_REDUNDANT], count)`, the copies borrowed from the packet and how many of the slots are used (the rest are empty).
- `split_redundant(flags, body)` → `((copies, count), frames)`: the copies (empty, count 0, without `REDUNDANT`) and this packet's frames; `BadRedundancy` when malformed. `write_redundant(copies, out)`: appends the count, lengths and copies (nothing for no copies); with the frames after it, `split_redundant` gives back the same. Tests `audio::redundant_blocks_round_trip` (proptest), `audio::malformed_redundancy_is_rejected`.
- `is_audio_datagram(bytes)`: media header version and track Audio or Voice (rest unchecked).
- `object_header(track, seq, payload_len, epoch_hint)`: single-object group header (`LAST_OBJECT`, `object` 0, `object_count` 1, `group` = `seq`).

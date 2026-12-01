# coroom-proto: media, media::error

## media

Media header v2 following the Media over QUIC data model (tracks, groups, objects). Every media datagram carries a 16-byte big-endian `ObjectHeader` followed by its payload. Model as in MoQ (`docs/development/architecture-stack.md`): a **track** (`Track`) is a media flow; a **group** is a video frame or an audio batch; an **object** is a piece of a group that fits in a datagram. FEC repair objects (RaptorQ, RFC 6330) carry the `REPAIR` flag and the repair symbol index in `object`. The custom protocol is the 1.0 choice; `moq-transport` is an evolving draft (`docs/development/architecture-stack.md`) and this layout allows adopting it without changing the rest of the stack.

| Bytes | Field |
|---|---|
| 0 | `version` (= 2) |
| 1 | `track` |
| 2 | `flags` (`KEYFRAME`, `LAST_OBJECT`, `REPAIR`) |
| 3 | reserved (written 0, ignored on read) |
| 4..8 | `group` |
| 8..10 | `object` |
| 10..12 | `object_count` (source objects in the group) |
| 12..14 | `payload_len` |
| 14..16 | `epoch_hint` (low 16 bits of the SFrame epoch; informational for the relay, which does not decrypt) |

- `Track` (`repr(u8)`): Video 0 (host video), Audio 1 (game audio), Voice 2 (room voice), Input 3 (guest input), Control 4 (control datagrams), Probe 5 (link probe: trains of filler datagrams with which the receiver measures what the path delivers, `ControlMessage::ProbeResult`; no content, not counted as media). `ALL`, `id()`, `from_id()`.
- `ObjectHeader { track, flags, group, object, object_count, payload_len, epoch_hint }`; `object` is the source index or, with `REPAIR`, the repair symbol index.
  - Constants: `VERSION` 2, `LEN` 16, `MAX_PACKET` 1200 (header + payload; if the QUIC path negotiates less, the sender uses that), `MAX_PAYLOAD` 1184, flags `KEYFRAME` 0b001 (intra group, random access point), `LAST_OBJECT` 0b010 (last source object of the group), `REPAIR` 0b100 (FEC repair object), `KNOWN_FLAGS`.
  - `is_keyframe`, `is_last_object`, `is_repair`; `write_to`, `to_bytes`.
  - `parse(bytes)`: reads and validates the header from the start (does not check the payload): version, known track, no unknown flags, `object_count > 0`, `payload_len ≤ MAX_PAYLOAD`; a repair object must not be flagged last; a source object needs `object < object_count` and `LAST_OBJECT` iff `object + 1 == object_count`.
  - `parse_datagram(bytes)` → `(header, payload)`; the datagram must be exactly `LEN + payload_len` bytes (`Truncated` if shorter, `Inconsistent` if longer).

## media::error

- `ProtoError`: `Truncated { needed, available }`, `UnsupportedVersion(u8)`, `UnknownTrack(u8)`, `UnknownFlags(u8)`, `ZeroObjectCount`, `ObjectIndexOutOfRange { index, count }`, `PayloadTooLarge(u16)`, `Inconsistent(&'static str)` (object contradicts itself or earlier ones of the group). English `Display`.

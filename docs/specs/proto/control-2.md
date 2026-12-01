# coroom-proto: control::datagram

## control::datagram

Control message copies in datagrams of track `Track::Control`, plus classification helpers on
`ControlMessage`.

- `ControlMessage::members_within_limits(&[Member])`: `Members` within its limits (count <=
  `MEMBERS_MAX`, names <= `MEMBER_NAME_MAX`); nothing else checked.
- `ControlMessage::is_urgent()`: may also travel in a control datagram: messages that are urgent and
  idempotent (`Nack`, `KeyframeRequest`, `Feedback`; the sender does not apply the same `Feedback`
  twice).
- `ControlMessage::fits_datagram()`: urgent ones plus `Cursor`, which travels in numbered datagrams
  (last one wins; the stream only carries a slow-rate copy in case datagrams do not pass).
- `control_datagram(&ControlMessage) -> Option<Vec<u8>>`: copy of an urgent message in a control
  datagram: single-object media header with the `postcard` message as payload. The message still
  goes on the control stream; the datagram only avoids a loss holding it behind QUIC retransmission
  (its PTO, 60-70 ms with 20 ms RTT). `None` if not urgent or too big. Equals
  `control_datagram_tagged` with tag 0.
- `control_datagram_tagged(&ControlMessage, tag) -> Option<Vec<u8>>`: datagram of any message that
  `fits_datagram`, with `tag` in the header `group`. The sender sets the tag: the host numbers its
  `Cursor`s (guest drops out-of-order ones). Header: `track = Control`, `flags = LAST_OBJECT`,
  `group = tag`, `object = 0`, `object_count = 1`, `payload_len`, `epoch_hint = 0`. `None` if the
  message does not go in datagrams or exceeds `ObjectHeader::MAX_PAYLOAD`.
- `is_control_datagram(&[u8])`: first two bytes are `ObjectHeader::VERSION` and the control track id
  (rest not validated).
- `parse_control_datagram(&[u8]) -> Result<ControlMessage, ProtoError>`: message of a control
  datagram; only datagram-eligible messages are accepted; tag ignored.
- `parse_control_datagram_tagged(&[u8]) -> Result<(u32, ControlMessage), ProtoError>`: tag and
  message. Errors: header errors from `ObjectHeader::parse_datagram`;
  `ProtoError::Inconsistent("not a control datagram")` if track is not control or
  `object_count != 1`; `Inconsistent("control message that does not travel in datagrams")` if the
  decoded message is not eligible; `Inconsistent("invalid control message")` if it does not decode.

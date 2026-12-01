# coroom-server: signal::session

## signal::session

- `Hub::run(stream, remote)` (pub): serves one session's signalling stream until it closes. A
  writer task encodes queued messages. Authentication within `AUTH_TIMEOUT`; on rejection the error
  is sent and the stream closed. Then `Observed`, presence greeting (friends' `Presence`/`Activity`
  and `OwnRooms`, sent even empty: what the client remembered from before reconnecting is no longer
  valid), then the message loop until EOF, invalid message or close signal. On exit: leave, announce
  offline if last session, announce changed activities, give the writer 2 s.
- `read_message(reader, buffer)`: reads one complete message; `None` if the stream closes or the
  message is invalid. A length prefix above `MAX_SIGNAL_MESSAGE` ends the session without waiting
  for or storing the body (finding S-2).

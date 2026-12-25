# coroom-transport: quic

## quic

Peer-to-peer QUIC: one `Endpoint` per process, one `PeerConnection` per peer.

- The `Endpoint` wraps a `quinn::Endpoint` over **a single UDP socket** (`[::]:0` dual stack when the
  system allows, else `0.0.0.0:0`) acting as client and server at once, so NAT hole punching
  (`connect`), signalling (`signal`) and the relay leave from the same port and the server sees the
  same reflected address for all of them.
- TLS 1.3 with raw public keys and X25519MLKEM768 key exchange (`tls`); ALPN `coroom-p2p/1` between
  peers. Transport: datagrams for media (RFC 9221), path migration enabled, media congestion
  controller (`rate::MediaController`) unless BBR is requested. Signalling (HTTP/3) carries no media
  and uses quinn's default controller (`Congestion::Standard`).
- Buffers: the socket asks the OS for `SOCKET_BUFFER` both ways (a keyframe of hundreds of KB arrives
  in a few ms; the 64 KB Windows default or the ~208 KB `net.core.rmem_max` on Linux dropped it
  whole). Each connection's outgoing datagram queue holds about 250 ms at max bitrate
  (`datagram_send_buffer`): more would be stale video.
- Streams: the first byte of every bidirectional stream gives its type (`STREAM_CONTROL = 0x01`,
  `STREAM_INPUT = 0x02`, `STREAM_BLOB = 0x03`, see `docs/specs/transport/bulk.md`). The guest always opens control (`open_control`), the host accepts it
  (`accept_control`); both exchange `Hello` and then length-framed `ControlMessage`s. Through the
  relay it works the same: the relay opens one control stream per guest on the host connection.
  A stream nobody takes waits to be handed over only while its connection lives.
- Per-track datagrams: one task per connection reads every datagram and splits by header track:
  input (`coroom_proto::input`, track `Input`) to `read_input_datagram`, audio (`Audio`, `Voice`) to
  `read_audio_datagram`, control (`Control`) to `read_control_datagram`, the rest (video) to
  `read_datagram`. Input and audio never go through the FEC/NACK media reassembler. Each queue keeps at
  most `DATAGRAM_QUEUE` datagrams and drops the oldest when full (as quinn does).

Constants:

| Name | Value | Rationale |
|---|---|---|
| `KEEP_ALIVE` | 2.5 s | three fit in `IDLE_TIMEOUT`, so two lost in a row do not kill a live connection |
| `MAX_ACK_DELAY` | 5 ms | ACK-frequency extension. Without it the peer may wait 25 ms to ack and PTO adds it: a lost `Nack`/`KeyframeRequest` on the control stream with little traffic behind was resent 60-70 ms later at 20 ms RTT; with 5 ms about 40 ms |
| `IDLE_TIMEOUT` | 8 s | was 15 s, leaving the guest frozen 15 s on a dead path (NAT forgetting the mapping, VPN renegotiating); the guest media watchdog acts first (3 s without datagrams or `Pong`), this is QUIC's fallback |
| `INITIAL_MTU` | 1252 | initial and minimum UDP payload: just enough for 1200-byte datagrams (`ObjectHeader::MAX_PACKET`) plus the QUIC short header. Also quinn's `min_mtu`, the floor of its black-hole detection: with the default 1200 floor, random loss of large datagrams (all media packets are "large") is mistaken for an MTU drop, the MTU falls mid-frame and prepared objects and their `Nack` resends are never sent. With 1252 media datagrams never count as suspicious. Trade-off: a path whose MTU is below 1280 IP bytes does not work; fallback is lowering this to 1200 so media uses the remaining `max_datagram_size` (`max_packet`, 1162) |
| `DEFAULT_MTU_UPPER_BOUND` | 1452 | quinn's default MTU probe ceiling (UDP payload) |
| `MTU_HEADERS` (private) | 48 | IPv4 (20) + UDP (8) + 20 margin for a tunnel or IPv6 (40) not shown by the route table |
| `HELLO_TIMEOUT` | 5 s | max wait for the control stream greeting and for a stream's type byte |
| `DATAGRAM_BUFFER` (private) | 4 MiB | receive datagram buffer per connection; ceiling of the send queue |
| `SEND_QUEUE_TIME` | 250 ms | media older than this in the send queue is stale; quinn drops the oldest when full |
| `MIN_SEND_BUFFER` (private) | 512 KiB | send-queue floor: lets a low-bitrate keyframe through |
| `SOCKET_BUFFER` | 8 MiB | requested `SO_RCVBUF`/`SO_SNDBUF` |
| `SMALL_SOCKET_BUFFER` (private) | 1 MiB | a granted receive buffer below this logs a warning |
| `DATAGRAM_QUEUE` | 4096 | datagrams each per-track queue holds before dropping the oldest |
| `MAX_UNCLAIMED` (private) | 16 | unexpected incoming peer connections kept for `accept_peer`; oldest closed with reason `unclaimed` |
| `CONTROL_QUEUE` (private) | 1024 | queued control messages per connection |

Public items (all at `coroom_transport::quic::*`; `Path`, `EndpointOptions`, `Endpoint`,
`PeerConnection`, `BiStream`, `ControlStream`, `ControlSender`, `ControlReceiver` also at crate root):

- `Path { Direct, Relayed }`: connection route; `Display` is `direct` / `relay`.
- `EndpointOptions { congestion, initial_target_kbps }`: default `Congestion::Media` and
  `RateConfig::default().start_kbps`. `max_kbps()` returns `initial_target_kbps` (the user's max is
  given as initial target) and sizes the send queue.
- `BiStream = (quinn::SendStream, quinn::RecvStream)`.
- `canonical(addr)`: maps IPv4-mapped IPv6 (`::ffff:a.b.c.d`) to IPv4.

## quic::config

- `mtu_upper_bound(adapter_mtu) -> u16`: `adapter_mtu - 48` clamped to
  [`INITIAL_MTU`, `DEFAULT_MTU_UPPER_BOUND`]. Without this ceiling quinn probes up to 1452 and on
  Windows each probe that does not fit the adapter (a tunnel, PPPoE 1492) fails `sendto` with
  `WSAEMSGSIZE` (10040), which quinn logs as a connection send error instead of a lost probe.
  Examples: 1500 -> 1452, 1492 -> 1444, 1400 -> 1352, 1280/0 -> 1252, 65536 -> 1452.
- `local_mtu_upper_bound()` (private): the ceiling for the default-route adapter MTU
  (`nat::default_route`), or `None` (quinn's ceiling) if unknown.
- `datagram_send_buffer(max_kbps)`: `SEND_QUEUE_TIME` worth of bytes at `max_kbps`, clamped to
  [512 KiB, 4 MiB].
- `transport_config(shared, congestion)`: common transport config (peers, relay, signalling; the
  server uses it too): keep-alive, idle timeout, initial and min MTU, datagram buffers, congestion
  controller factory, ACK frequency with `MAX_ACK_DELAY`.
- `endpoint_transport_config` (private): the above with the `datagram_send_buffer(max_kbps)` send
  queue and, when known, the MTU probe ceiling.
- `endpoint_config()`: `quinn::EndpointConfig` **without greasing the QUIC fixed bit** (RFC 9287);
  telling relay frames from QUIC packets on the same socket depends on it
  (`coroom_proto::relay::is_relay_frame`). Shared by clients and server.
- `path_mtu_upper_bound(adapter, relayed)` (private): direct -> the adapter ceiling; relayed ->
  (adapter or 1452) minus `coroom_proto::relay::DATA_HEADER`, never below `INITIAL_MTU`.
- `server_config` (private): per-connection server config with its own `CongestionShared`
  (each connection has a controller with its own state) and migration enabled.

## quic::udp

- `grow_socket_buffers(socket)`: requests `SOCKET_BUFFER` for receive and send. On Linux, when the
  process has `CAP_NET_ADMIN` in its permitted set (the server image's file capability, granted by
  the Compose file's `cap_add`), it forces them with `SO_RCVBUFFORCE`/`SO_SNDBUFFORCE` past
  `net.core.rmem_max`/`wmem_max`, making the capability effective on the calling thread only for
  those two calls (`udp/force.rs`). Otherwise, or if forcing fails, the usual request, which Linux
  caps. Logs what it got (`recv`, `send`, `forced`; Linux reports double what it reserves). Used by
  client endpoints and by the server relay socket: with OS defaults (208 KB on Linux) the relay
  lost the whole keyframe of every burst that did not fit. Warns with the sysctl hint
  (`net.core.rmem_max=8388608 net.core.wmem_max=8388608`) when receive is below 1 MiB.
- `bind_udp_socket(addr)`: UDP socket with grown buffers, dual stack when `addr` is `[::]`; taken as
  is by `quinn::Endpoint::new` on clients and server.
- `bind_socket(addr)` (private): `addr`, or `[::]:0` dual stack falling back to `0.0.0.0:0`.
- `SendRaw for HookedSocket<RelayHook>`: sends a raw relay frame; failures are only logged.

## quic::timers

`high_resolution_timers()` (Windows only, once per process): Windows timers wake every 15.6 ms by
default, so quinn's pacer (2 ms bursts) and tokio sleeps were up to 15 ms late, collapsing
throughput and raising latency. Like games and streaming clients, the process requests 1 ms once
(`timeBeginPeriod(1)`); since Windows 10 2004 this only affects this process and is released on exit.
Windows 11 also ignores it when the window is hidden/minimized (or there is none) unless the process
opts out with `SetProcessInformation(ProcessPowerThrottling)` and
`PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION` (bit set in the control mask, state mask 0:
"do not throttle the resolution"). No-op elsewhere. These are the only `unsafe` calls in the crate.

## quic::endpoint

`Endpoint`: coroom QUIC endpoint, one UDP socket, client and server at once. Cheap to clone (copies
share the socket). Must be created inside a tokio runtime.

- `bind(identity, addr, options)`: opens the socket (`addr` or the dual-stack default), builds the
  peer TLS server config with an empty admitted set and spawns the accept loop. Error
  `Protocol("the Endpoint needs a tokio runtime")` outside a runtime.
- `local_addr`, `public_key`, `options`, `quinn` (underlying endpoint, for signalling and tests).
- `admit(key)`: accept `key` as an incoming client (a room peer). `revoke(key)`: stop admitting it
  (open connections stay; close them separately).
- `close()`: closes the endpoint and all its connections (code 0, reason `close`).
- `map_addr` (private): with a dual-stack socket IPv4 addresses are written IPv4-mapped.

## quic::dial

- `Endpoint::connect_peer(addr, expected)`: QUIC client to peer `expected` (ALPN `coroom-p2p/1`).
  Handshake fails if the other end's raw key is not `expected` or it has not admitted us; a
  mismatching key closes with code 1 / `identity` and returns `Tls("unexpected peer identity")`.
  Through a virtual relay address the connection records the relay and uses the relayed MTU ceiling.
- `Endpoint::bind_relay(params)`: binds the socket to the room relay; while the `RelayBinding` lives
  each room peer is reachable at its virtual address (`socket::virtual_addr`) with `connect_peer`,
  and its incoming connections arrive through it.
- `Endpoint::connect_server(addr, server_name, trust, alpn)`: connects to the coroom server. The
  relay (`Alpn::P2p`) carries media and uses the endpoint's controller; signalling (`Alpn::Http3`)
  uses `Congestion::Standard` (its streams need not follow a video bitrate).

## quic::accept

- Accept loop: each incoming connection gets its own server config; failed handshakes and refusals
  are logged at debug. A connection without a raw key is closed (code 1, `identity`). The verified
  peer goes to its `incoming_from` waiter, else to the unclaimed queue (capped at `MAX_UNCLAIMED`).
- `Endpoint::incoming_from(key)`: receiver of incoming connections from `key`, including those that
  already arrived; replaces an earlier wait for the same peer. `forget(key)` removes it.
- `Endpoint::accept_peer()`: next incoming connection of an admitted peer nobody was waiting for.

## quic::datagrams

- `DatagramQueue` (private): per-track queue, newest wins when full. Each datagram carries the
  instant quinn delivered it (`route_datagrams`), not when the reader pops it: probe-train dispersion
  and OWD samples are measured on arrival and the media receiver may be slow to read (at connect the
  guest measured RTT for a second before reading, the 96 datagrams of two probes left the queue at
  once, the probe measured Gbit/s and the first keyframe went out at the user max).
  `pop` (async, single reader, cancel-safe, `None` once closed and empty), `pop_blocking(timeout)`
  (`Ok(None)` on timeout, `Err(())` once closed and empty), drop counter.
- `TrackQueues` + `route_datagrams`: split by track until the connection closes, then close all
  queues; counts every received datagram.

## quic::peer

`PeerConnection`: QUIC connection to a peer (direct) or to the relay. Cheap to clone.

- `quinn()`, `peer_key()` (TLS-verified identity; `None` for the relay, whose certificate is the
  server's), `path()` (`Relayed` if it goes through the relay or the remote is virtual),
  `remote_address()` (canonical; through the relay, the relay's address), `rtt()`, `stats()`.
- `congestion()`: state shared with the connection's congestion controller;
  `set_target_kbps(kbps)` sets the target that sizes the media controller window.
- `closed()`: waits for close and returns the reason. `close(reason)`: closes with code 0.

## quic::reads

- `max_packet()`: max media datagram, `ObjectHeader::MAX_PACKET` or less if the path negotiated
  less; `0` if the peer does not support datagrams.
- `datagram_queued_bytes()`: datagram bytes waiting to leave (blocked by the congestion window):
  capacity at creation minus current free space.
- `send_datagram` (non-blocking; quinn drops the oldest when full).
- `read_datagram` / `read_datagram_timed` (media, with arrival instant), `read_input_datagram`,
  `read_control_datagram` (copies of `Nack`, `KeyframeRequest`, `Feedback`, `Cursor`; see
  `coroom_proto::control::control_datagram`), `read_audio_datagram`: one reader at a time each;
  error is the connection close reason or `Closed`.
- `read_audio_datagram_blocking(timeout)`: for a dedicated audio thread outside the runtime.
- `datagrams_received()` (any track; the guest media watchdog), `audio_datagrams_dropped()`,
  `datagrams_dropped() -> (media, input)`.

## quic::streams

- `open_control(hello)` (guest): opens a bi stream, writes type byte and `Hello`, waits for the
  peer's `Hello`. `accept_control(hello)` (host; one per guest through the relay): takes the next
  control stream, reads its `Hello`, answers with `hello`.
- `open_input()` (guest) / `accept_input()` (host, one per guest, also through the relay); the
  format inside is `coroom_proto::input`.
- Stream routing: reads the type byte within `HELLO_TIMEOUT`; unknown types are stopped with code 1.
- Hello check: timeout `Timeout("control stream greeting")`; version mismatch
  `Protocol("the peer speaks protocol version X and this one is Y")`; non-Hello first message
  `Protocol("the control stream does not start with Hello")`; clean end `Closed`.

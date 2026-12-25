# coroom-transport

## overview

Transport of coroom over QUIC. Depends only on `coroom_proto` and `coroom_crypto` (`docs/development/architecture.md` §5), re-exported as `proto` and `crypto` so the apps in `apps/` do not depend on them directly.

| Module | Contents |
|---|---|
| `quic` | `Endpoint` (one UDP socket per process, client and server at once, TLS 1.3 with raw public keys and X25519MLKEM768 key exchange) and `PeerConnection` with its datagrams, control stream, input stream and blob streams |
| `bulk` | `BulkPacer`: the rate of a bulk transfer (a chat picture) that yields to live media on the same path |
| `media` | `MediaSender` and `MediaReceiver` (objects with RaptorQ FEC, pacing, NACK, deadlines and a clock from `Ping`/`Pong`) |
| `rate` | SCReAM-like `RateController` and the `quinn` congestion controller for media |
| `connect` | `Connector` (simultaneous NAT opening with candidates and a fallback relay) |
| `nat` | `Mapper` (opens the `Endpoint` port on the router with PCP, NAT-PMP or UPnP so peers arrive directly) |
| `signal` | `SignalClient` (signalling over WebTransport from the same socket) |
| `api` | `ApiClient` (accounts, friends and usage API over HTTP/3 with an HTTP/2-over-TCP fallback) |
| `download` | large HTTPS downloads with redirects and resumption (`Range`), for new application versions |
| `loopback` | the UDP loop of the local latency probe |
| `lossy` | (feature `test-util`) UDP proxy with loss and delay for tests |

Root re-exports: `RecvStream` and `SendStream` from `quinn` are the halves of a QUIC stream (those of the input stream).

## Cargo.toml

- Description: QUIC transport for coroom: datagrams, FEC, NACK, rate control, NAT and relay client.
- Feature `test-util`: UDP proxy with loss and delay (`lossy::UdpLossy`) for the tests of this crate and of the others.
- `raptorq`: on every architecture except 32-bit ARM it is built with `std`. RaptorQ 2.0.1 with `std` compiles on 32-bit ARM a NEON path with intrinsics that on stable Rust only exist on aarch64 (`std::arch::arm` is unstable); without `std` it uses the generic path everywhere. The server's arm/v7 image (32-bit Raspberry Pi) is built without it.
- `rustix` (feature `param`, 32-bit ARM Linux only): reads `AT_HWCAP2` to know whether the CPU accelerates AES-GCM, to choose the TLS suite (`tls.rs`).
- `windows` (Windows only): `timeBeginPeriod` and `SetProcessInformation` give 1 ms resolution to the QUIC pacer and the timers, also with the window hidden or minimised (see `quic.rs`); `GetIpForwardTable2` finds the default gateway to open the port on the router (`nat.rs`).
- Dev-dependency on itself with `test-util` so integration tests get `lossy`.

## error

`TransportError`: error of the QUIC transport, media, connection or signalling. Messages are in English. `is_certificate_rejected()`: the server's certificate was refused (`Tls`, or a connection that failed with "invalid peer certificate"), so its identity changed.

| Variant | Meaning | `Display` |
|---|---|---|
| `Io(io::Error)` | UDP socket or stream error | `network error: {err}` |
| `Connect(quinn::ConnectError)` | the QUIC connection could not start | `could not start the QUIC connection: {err}` |
| `Connection(quinn::ConnectionError)` | the QUIC connection closed or failed | `QUIC connection lost: {err}` |
| `Write(quinn::WriteError)` | error writing to a stream | `could not write to the stream: {err}` |
| `Read(quinn::ReadExactError)` | error reading from a stream | `could not read from the stream: {err}` |
| `Datagram(quinn::SendDatagramError)` | a datagram could not be sent | `could not send the datagram: {err}` |
| `Tls(String)` | invalid TLS configuration | `invalid TLS configuration: {err}` |
| `Proto(ProtoError)` | invalid media header | `invalid media datagram: {err}` |
| `Codec(CodecError)` | invalid control or signalling message | the codec error text |
| `Protocol(String)` | the peer does not speak the expected protocol | `protocol error: {err}` |
| `FrameTooLarge(usize)` | the frame does not fit in a group (`u16::MAX` objects) | `frame of {len} bytes is too large for a group` |
| `Timeout(&'static str)` | a wait timed out | `timed out: {what}` |
| `Closed` | the other end closed the stream or connection | `the other end closed the connection` |
| `Rejected { code, message }` | the signalling server rejected the request (`code`: server error code, `message`: server text) | `the server rejected the request ({code}): {message}` |
| `Unreachable` | no candidate nor the relay answered | `could not reach the peer either directly or through the server relay` |
| `InvalidUrl(String)` | invalid server URL | `invalid server URL: {err}` |
| `Api { status, code, message }` | the server API answered with an error (`status`: HTTP status, `code`: stable error code such as `invalid_credentials`, `message`: server text) | the server's `message` |

- `source()` returns the wrapped error for `Io`, `Connect`, `Connection`, `Write`, `Read`, `Datagram`, `Proto`, `Codec`.
- `From` conversions: `io::Error`, `quinn::ConnectError`, `quinn::ConnectionError`, `quinn::WriteError`, `quinn::ReadExactError` (`FinishedEarly` becomes `Closed`), `quinn::SendDatagramError`, `ProtoError`, `CodecError`, `rustls::Error` (as `Tls(text)`).

## Modules

- [api](transport/api.md): `api`, `api::http3`, `download`, `download::target`, `socket`, `signal`, `signal::url`, `relay`, `relay::hook`
- [quic](transport/quic.md): `quic`, `quic::config`, `quic::udp`, `quic::timers`, `quic::endpoint`, `quic::dial`, `quic::accept`, `quic::datagrams`, `quic::peer`, `quic::reads`, `quic::streams`
- [quic-2](transport/quic-2.md): `quic::control`
- [bulk](transport/bulk.md): `bulk`, `quic::blob`
- [tls](transport/tls.md): `tls`, `tls::provider`, `tls::identity`, `tls::verify`, `tls::admitted`, `tls::trust`, `tls::inspect`, `tls::configs`, `eyeballs`, `webtransport`, `webtransport::wire`
- [connect](transport/connect.md): `connect`, `connect::report`, `connect::candidates`, `connect::connector`, `connect::punch`, `connect::settle`
- [media](transport/media.md): `media`, `media::frame`, `media::limits`, `media::repair`, `media::probe`, `media::pacing`
- [media-2](transport/media-2.md): `media::timer`, `media::clock`, `media::sender`
- [media-3](transport/media-3.md): `media::reassembly`, `media::receiver`
- [rate](transport/rate.md): `rate`, `rate::consts`, `rate::config`, `rate::controller`
- [rate-2](transport/rate-2.md): `rate::probe`, `rate::probe_result`, `rate::burst`, `rate::update`, `rate::measure`, `rate::window`, `rate::congestion`, `rate::tests`
- [nat](transport/nat.md): `nat`
- [nat-2](transport/nat-2.md): `nat`
- [loopback](transport/loopback.md): `fec`, `lossy`, `loopback`
- [tests](transport/tests.md): `tests`, `Tests`

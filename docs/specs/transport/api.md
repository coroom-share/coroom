# coroom-transport: api, download, socket, signal, relay

## api

Client of the server accounts API (`coroom_proto::api`).

- `ApiClient` speaks **HTTP/3** with `h3` over its own client `quinn::Endpoint` (the API does not need to leave from the media socket) and, if UDP does not arrive within `H3_CONNECT_TIMEOUT`, uses the **HTTP/2 over TLS over TCP** fallback (`hyper` + `tokio-rustls`; HTTP/1.1 if the server does not negotiate `h2`) on the same port or the one from `with_tcp_port`. Trust in the server is the same as for signalling (`ServerTrust`).
- Once HTTP/3 fails or does not answer within `H3_REQUEST_TIMEOUT`, the client switches to TCP for good (`tcp_only` set, HTTP/3 connection dropped).
- The HTTP/3 connection is reused between requests: an `ApiClient` must always be used from the same `tokio` runtime.
- All addresses of the host are tried at once, staggered (`eyeballs::first_to_connect`): one that does not answer does not hold back the other.

| Constant | Value | Meaning |
|---|---|---|
| `H3_CONNECT_TIMEOUT` | 3 s | maximum QUIC handshake wait before falling back to TCP |
| `H3_REQUEST_TIMEOUT` | 8 s | maximum HTTP/3 request wait before falling back to TCP |
| `TCP_CONNECT_TIMEOUT` | 3 s | maximum TCP connect + TLS handshake of the fallback: a hung server (port open, no answer) does not hold the request for the whole `REQUEST_TIMEOUT` |
| `REQUEST_TIMEOUT` | 15 s | maximum wait of a TCP request |
| `MAX_RESPONSE` (private) | 1 MiB | maximum response size (`response too large` otherwise) |
| `JSON` (private) | `application/json` | content type of JSON bodies |

Types:

- `ApiClient`: client of a coroom server's `/api/v1`. `Debug` shows server authority, TCP port and whether authenticated, never the token.
- `ServerProbe`: what `ApiClient::probe` says about a server: `name` (program name, `coroom-server`), `version`, `protocol` (protocol version), `http3` (answered over HTTP/3/UDP from this machine; otherwise TCP), `udp_reachable` (the server's own UDP self-check, `None` if unknown), `fingerprint` (SHA-256 of the presented certificate), `untrusted` (`None` if system roots validate the certificate; otherwise why, e.g. self-signed).
- `RawResponse`: raw response: `status`, `body`, `http3` (`false`: arrived over TCP).

Builders and accessors:

- `new(server_url, trust)`: client for `https://host[:port]` without a session; TCP port defaults to the URL port.
- `with_header(name, value)`: adds `name: value` to every request (`User-Agent` and `Accept` for the GitHub releases API in the new-version notice). Error `Protocol("invalid header {name}")`.
- `with_token(token)`: sends `Authorization: Bearer {token}` on every request. Refused (`Tls`) when the trust is `ServerTrust::Inspect`: credentials are never sent to an untrusted server.
- `with_tcp_port(port)`: TCP port of the HTTP/2 fallback (default: the URL's).
- `tcp_only()`: TCP only, never tries HTTP/3.
- `host()`, `token()`.
- `h3_connections()`: how many HTTP/3 connections this client opened: one while it stays alive, however many requests it makes.

Requests:

- `get(path)`: `GET` of a full path (without `/api/v1`) with the `with_header` headers: for services that are not a coroom server.
- `raw(method, path, body)`: raw request to `/api/v1{path}` with a JSON body (HTTP/3, falling back to TCP as above).
- `json(method, path, body)`: serialises `body`, checks the status and deserialises the response (an empty body reads as `null`). Non-success statuses become `TransportError::Api` from the server's `ApiError` body, or `{ error: "http", message: "the server answered {status}" }` if the body is not one.
- TLS config: `ServerTrust::Inspect` uses the inspecting client config (only `probe` uses it); any other trust uses `tls::server_client_config_with`. ALPN `h3` over QUIC; `h2`, `http/1.1` over TCP. HTTP/2 uses the absolute URI; HTTP/1.1 sends the path plus `Host`.
- `probe(server_url, tcp_port)`: checks a server before logging in ("Add server"): reads `/version` and `/health` without credentials with `ServerTrust::inspect`, reports which certificate it presents (and whether system roots validate it), whether it answered over HTTP/3 (UDP) from here and whether the server sees itself over UDP (`udp_reachable`). `tcp_port`: the fallback's if it is not the URL's. `/version` must succeed; `/health` is optional. Errors: `{path}: the server answered {status}`, `{path}: invalid JSON: …`, `the server presented no certificate`.

Endpoints (all under `/api/v1`):

| Method | Call | Notes |
|---|---|---|
| `setup_status` | `GET /setup` | |
| `setup(username, password)` | `POST /setup` | creates the first administrator |
| `login(username, password, identity, device_name)` | `POST /auth/login` then `POST /auth/login/complete` | device-challenge login, see below |
| `logout` | `POST /auth/logout` | revokes the token |
| `me` | `GET /me` | |
| `devices` | `GET /me/devices` | devices of the account |
| `delete_device(id)` | `DELETE /me/devices/{id}` | unlinks a device (ends its session) |
| `redeem_invitation(code, username, password, display_name)` | `POST /invitations/redeem` | creates the account with an invitation code |
| `friends` | `GET /friends` | |
| `add_friend(username)` | `POST /friends/requests` | requests friendship (or accepts it if the other already asked) |
| `accept_friend(id)` | `POST /friends/requests/{id}/accept` | |
| `decline_friend(id)` | `DELETE /friends/requests/{id}` | declines or withdraws a request |
| `remove_friend(id)` | `DELETE /friends/{id}` | |
| `usage` | `GET /usage` | |
| `set_avatar(png)` | `PUT /me/avatar` (`AVATAR_CONTENT_TYPE`) | uploads the own avatar (a square, already reduced PNG); the server validates and re-encodes it; returns the user with the new version |
| `delete_avatar` | `DELETE /me/avatar` | removes the own avatar |
| `avatar(user_id)` | `GET /users/{id}/avatar` | the user's avatar PNG; `None` on 404 |
| `create_user(user)` | `POST /admin/users` | administrator |
| `create_invitation(invitation)` | `POST /admin/invitations` | administrator |
| `admin_login(username, password)` | `POST /auth/login` | administrator web login (no device) |

Device-challenge login (`login`): sends the public key of the `Identity` and the device name, receives `LoginChallenge`, signs `challenge_message(server_host, challenge)` (`server_host || challenge`) and receives the session token, linking the identity to the account. Before signing it checks that `server_host` equals the URL host (ASCII case-insensitive): this way a server cannot make a client sign another server's challenge (error: the server presents itself as "X" but the URL is for "Y"; use the URL with its public name, `COROOM_PUBLIC_HOST`). The challenge must be 32 bytes of hex (`invalid device challenge`). Finding C-2 of `docs/development/security.md`: what the device signs at login falls only into the device-challenge signature domain, for any valid server name (tested in `tests/api.rs`).

## api::http3 (private)

`H3Conn`: the client `quinn::Endpoint`, its connection, the `h3` request sender and the driver task. Dropping it closes connection and endpoint (reason `fin`) and aborts the driver. A new connection is opened only when there is none or the previous one has a close reason; each request body is streamed and the response read up to `MAX_RESPONSE`. Local bind address is `[::]:0` or `0.0.0.0:0` matching the target family.

## download

Downloads of large files over HTTPS (the packages of a new version).

- `get` opens a `GET` over TCP with TLS 1.3 (HTTP/2, or HTTP/1.1 if the server does not negotiate `h2`), follows redirects (GitHub's `browser_download_url` answers 302 to its file server) and delivers the body in chunks (`Response::chunk`) without collecting it in memory.
- With `from > 0` it asks for the rest from that byte (`Range: bytes=N-`, RFC 9110 §14): if the server supports it, it answers 206 and the download continues where it stopped; otherwise 200 with the whole file.
- Only `https://`: a redirect to another scheme is rejected. Sends no credentials.

| Constant | Value | Meaning |
|---|---|---|
| `CONNECT_TIMEOUT` | 10 s | maximum TCP connect + TLS handshake |
| `RESPONSE_TIMEOUT` | 20 s | maximum wait for the response head (each hop is bounded by `CONNECT_TIMEOUT + RESPONSE_TIMEOUT`) |
| `IDLE_TIMEOUT` | 30 s | maximum wait without any body byte |
| `MAX_REDIRECTS` | 5 | redirects followed at most (`more than 5 redirects` otherwise) |

- `Response`: response in progress: `status` and `url` (after redirects), `content_length` (if given), `range` (with a 206, the first byte and the total from `Content-Range: bytes A-B/T`, total `None` for `/*`). Dropping it aborts the connection task.
- `Response::chunk()`: next body chunk (`None` at the end); fails with `Timeout` if nothing arrives in `IDLE_TIMEOUT`.
- `get(url, headers, from)`: `GET` with the system trust roots, following redirects, extra `headers` (the `User-Agent`), from byte `from` if > 0.
- `get_with(url, trust, headers, from)`: same with another trust (tests use a server with its own certificate). Any 3xx except 304 is followed (`redirect {status} without Location` if missing).

## download::target (private)

`Target`: a split `https://` URL: `host`, `port` (443 default), `authority` (`host` or `host:port`, without 443, IPv6 in brackets, as sent in `Host` and `:authority`), `path` (path with the query, `/a/b?c=d`; the fragment is dropped because it never travels to the server). Rejects non-https, empty host, userinfo (`@`), unclosed IPv6, bad port. `join(location)` resolves a redirect `Location`: absolute `https://`, scheme-relative `//host/…`, root-relative `/…` or directory-relative; any other scheme is an error. `content_range(value)` parses `bytes A-B/T` or `bytes A-B/*`.

## socket

UDP socket of coroom's `quinn::Endpoint`s, with a hook for relay frames.

- The forwarding relay (`coroom_proto::relay`) shares the socket with QUIC at both ends: on the server, next to HTTP/3 signalling; on the client, next to the direct connections and signalling.
- `HookedSocket` is the usual `quinn` socket (`quinn::udp::UdpSocketState` over the tokio socket, with GSO and GRO) plus a `SegmentHook` that looks at every datagram received from the addresses it cares about and decides whether `quinn` sees it as is, whether the hook keeps it (a relay frame), or whether `quinn` receives it as a QUIC packet from another address (a relay `Frame::Data`, which arrives as if from the origin peer). On send, the hook may divert a destination: the client sends to the relay what is addressed to a peer's virtual address (`virtual_addr`).
- What does not go through the relay is untouched: a send to a real address and a batch received from an address the hook does not inspect go straight to the socket and to `quinn`, byte for byte as without a hook.

Constants:

- `MAX_GSO_BYTES` = 64 000: maximum bytes of a GSO send (the limit of a UDP datagram with its header).
- `VIRTUAL_OCTET` = 240: first octet of relay peers' virtual addresses. 240.0.0.0/4 is reserved (RFC 1112 §4) and never goes on the wire; `quinn` accepts it as a destination.
- `VIRTUAL_PORT` = 1: port of virtual addresses (any non-zero).

Items:

- `virtual_addr(peer)`: virtual address `240.a.b.c:1` of relay peer `peer` (up to 2^24 peers per room).
- `virtual_peer(addr)`: the peer of a virtual address, also when written as IPv4-mapped IPv6; `None` for real addresses.
- `Segment`: what to do with a received datagram: `Quic` (QUIC packet from its source, to `quinn` as is), `Consumed` (the hook keeps it), `Deliver { from, skip }` (to `quinn` as a QUIC packet from `from`, without the first `skip` header bytes).
- `SegmentHook`: `inspects(from)` (whether datagrams from `from` go through `segment`; otherwise straight to `quinn`); `segment(io, from, to, datagram)` (decides for a datagram from `from` that arrived at local address `to` if the system gives it; may rewrite it in place and send through `io` without blocking); `flush(io)` (end of a received batch: send what the hook accumulated in `segment`; default no-op); `divert(destination)` (where a send goes; default `Direct`).
- `Divert`: `Direct` (to its destination as is), `Relay { relay, peer }` (to the relay at `relay`, with the header of peer `peer`), `Drop` (nowhere: a virtual address with no bound relay; `quinn` takes it as sent and the connection treats it as a loss).
- `NoHook`: inspects nothing; the socket behaves like `quinn`'s.
- `UdpIo`: tokio socket with the `quinn-udp` state (GSO, GRO, ECN). `map(addr)` puts `addr` in the socket family (IPv4-mapped when the socket is dual stack, i.e. bound to IPv6). `send(destination, from, contents, segment_size)` sends from local address `from` (or the one the system chooses), in GSO segments of `segment_size` (ignored if not smaller than the contents), without blocking. `max_gso_segments()`.
- `HookedSocket<H>`: `new(socket, hook)` wraps `socket` (sets it non-blocking); `io()` gives the socket to send outside `quinn`. Implements `quinn::AsyncUdpSocket`; its `UdpPoller` waits until the socket is writable.

Diverted send: each segment of a `quinn` transmit addressed to a virtual address gets the `data_header(peer)` prefix and goes to the relay, regrouped into GSO sends of at most `MAX_GSO_BYTES` (segment size `segment + DATA_HEADER`).

Receive filtering (`socket::filter`, private): each received batch from an inspected address is split per stride and passed through the hook. Consecutive delivered datagrams with the same address form a run: the first run stays in place (compacted), the others are queued as pending and copied into free slots on the next poll. GRO batch datagrams measure `stride` except the last; with the same header removed from all, a run is still a valid batch with the stride of its first datagram. A pending run that does not fit in a buffer is split by its stride (never happens with `quinn`'s buffers, which fit a whole GRO batch). Batches where every datagram was consumed are not reported to `quinn`.

## signal

Signalling client: WebTransport session `/signal` with the coroom server.

- `SignalClient::connect(server_url, token, endpoint, trust)` opens a QUIC connection (ALPN `h3`) **from the same `Endpoint`** as the media, establishes the WebTransport session (internal module `webtransport`), opens its bidirectional stream and sends `Auth` with the protocol version, the account session token (or the development one, if the server is in that mode) and the public key of the `Endpoint` identity, which the server requires to be linked to the token's user. The server replies `Observed` with the source address (the reflexive candidate for NAT opening) or `Error` (→ `TransportError::Rejected`); anything else is `unexpected reply to Auth`.
- Resolved addresses are canonicalised; with an IPv4-only socket, IPv6 addresses are dropped. All addresses are tried at once, staggered.
- `SignalSender`: cloneable send half; `send(message)` encodes and queues (waits if the queue is full; `Closed` if the writer is gone). Clones share one writer slot: `adopt(other)` moves every clone onto `other`'s connection (the host after the server comes back).
- `SignalClient`: `observed()` (source address seen by the server: reflexive candidate), `server_addr()` (server address reached; the relay listens on that same UDP socket), `sender()`, `send(message)`, `next_event()` (next server message; `None` if the session closed cleanly, `Closed` if it closed mid-message; cancel-safe without losing data), `rtt()` (smoothed RTT of the QUIC connection with the server), `close()` (closes the session).

## signal::url

- `SIGNAL_PATH` = `/signal`: default path of the signalling WebTransport session.
- `ServerUrl`: an already split `https://host[:port][/path]`: `host` (name or IP without brackets, for TLS), `port` (UDP, 443 if absent), `authority` (`host:port` as in `:authority`, IPv6 in brackets), `path` (session path, `SIGNAL_PATH` if absent or `/`).
- `ServerUrl::parse` accepts `https://coroom.example.com`, `https://127.0.0.1:4433`, `https://[::1]:4433/signal`…; rejects non-https, missing host, userinfo (`@`), unclosed IPv6 and invalid ports with `InvalidUrl`.

## relay

Binding with the forwarding relay (`coroom_proto::relay`): signatures shared by client and server, the client socket hook (`RelayHook`) and the live binding (`RelayBinding`).

Once bound, the relay is one more route of the `Endpoint`: each peer of the room has a virtual address (`virtual_addr`) that `quinn` connects to like any other, and the socket wraps those packets in `Frame::Data` frames to the relay and unwraps those coming from it. The QUIC connection is end to end between the peers (TLS with their identities, as when direct): the relay does not have their keys and only sees encrypted packets.

| Constant | Value | Meaning |
|---|---|---|
| `FIRST_RETRY` (private) | 200 ms | first wait of each binding step; doubles on each retry up to `MAX_RETRY` |
| `MAX_RETRY` (private) | 1 s | maximum wait between binding retries |
| `BIND_TIMEOUT` | 5 s | deadline of the whole binding |
| `REFRESH_INTERVAL` | 10 s | how often the relay is told the binding is still alive (even without data: the host of an empty room) |
| `BINDING_LIFETIME` | 40 s | how long the relay keeps a binding without traffic |

Signatures:

- `token_id(token)`: public identifier of a token, what travels instead of the token: first `TOKEN_ID_LEN` bytes of SHA-256(`"coroom relay id"` || token).
- `mac(key, message)`: HMAC-SHA256 truncated to `MAC_LEN`.
- `mac_eq(a, b)`: compares two MACs in constant time.
- `bind_mac(token, token_id, cookie)`: the peer's signature in a `Frame::Bind` (over `bind_message`).
- `bound_mac(token, cookie, peer, lifetime_s)`: the relay's signature in a `Frame::Bound` (over `bound_message`); never valid as a peer signature.

Types:

- `RelayParams`: `addr` (UDP address of the relay: the signalling server's), `token` (the `RelayToken` token).
- `BindingState`: `Bound { peer }` (bound as peer `peer` of the room) or `Lost(ErrorCode)` (the relay rejected or dropped it and it could not be redone).
- `RelayBinding`: live binding; when dropped the keep-alive task is aborted, the route and the frame channel are cleared and virtual peers become unreachable. `state()`, `watch()` (state changes: the relay drops it for quota, kick or closed room), `relay()` (relay address).
- `bind(io, hook, params)` (crate): binds the socket to the relay with `params` and keeps it alive in the background. While binding, the route exists but is not bound (packets to virtual peers are dropped).
- `SendRaw` (crate): sending frames outside `quinn` through the `Endpoint` socket.

Handshake (`relay::handshake`, private): Allocate → Challenge → Bind → Bound with retries; returns the peer the relay assigned.
- A `Challenge` echoing our token id gives the cookie and switches the request to a signed `Bind`.
- A `Bound` echoing the cookie is accepted only if its MAC verifies (otherwise logged and ignored).
- `Error(BadSignature)` after a cookie: the cookie expired between the two steps, so Allocate is sent again.
- `Error(NotBound)` is ignored: it answers a `Data` sent before binding (when redoing it) and is not about this binding.
- Other errors map to `Protocol` texts: version (`the relay speaks another protocol version`), unknown token, bad signature, not bound, quota (`the room used up its relay quota`), other code. Deadline: `Timeout("binding with the relay")`.

Keep-alive: sends `Refresh` every `REFRESH_INTERVAL`. On `Error(NotBound)` the relay forgot the binding (restart or expiry): it is redone with the same token without cutting connections and the state goes back to `Bound`. Any other error, or a failed redo, marks the route unbound and publishes `Lost(code)`.

## relay::hook

`RelayHook`: socket hook of a client `Endpoint`: the frames of the bound relay.
- Holds the route (relay address, canonical, and whether the relay confirmed the binding; until then packets to virtual peers are dropped) and the channel to the binding task.
- `inspects` only the relay address. `segment`: non-relay datagrams from the relay are signalling with the same server (`Quic`); `Data` with a packet is delivered from the peer's virtual address (mapped to the socket family) skipping `DATA_HEADER`; empty `Data` or unparsable frames are consumed; other frames go to the binding task and are consumed.
- `divert`: virtual destinations go to the relay when bound, otherwise `Drop`; real ones are `Direct`.
- `relay()`: address of the bound relay, if any.

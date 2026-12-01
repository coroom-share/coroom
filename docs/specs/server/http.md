# coroom-server: clock, quota, avatar, routes, routes::response, http3, http3::session, http3::request, tcp, probe, fuzzing

## clock
UTC dates without dependencies: Unix seconds, days since 1970-01-01 and their civil date (Howard Hinnant's `days_from_civil` / `civil_from_days` algorithms). Used for per-day and per-month relay accounting and the RFC 3339 dates in `/health`.

| Item | Meaning |
|---|---|
| `DAY` | Seconds per day (86 400). |
| `now()` | Unix seconds now (0 if the clock is before the epoch, saturates at `i64::MAX`). |
| `day_of(secs)` | Day since 1970 of a Unix time (Euclidean division, correct before 1970). |
| `civil_from_days(days)` | `(year, month, day)` of a day number. |
| `days_from_civil(y, m, d)` | Inverse of the above. |
| `month_range(day)` | First and last day (inclusive) of the month containing `day`. |
| `day_label(day)` | `YYYY-MM-DD`. |
| `month_label(day)` | `YYYY-MM`. |
| `parse_month(text)` | First day of the month `YYYY-MM`; `None` unless exactly 4+2 digits and month 1..=12. |
| `rfc3339(secs)` | RFC 3339 UTC timestamp, e.g. `2026-10-12T08:30:00Z`. |

## quota
Relay accounting and monthly quota.
- Bytes the relay forwards in a room are charged to the room's **host**, per UTC day (`relay_usage` table). Nothing about the content is ever stored, only byte counts.
- Charging is synchronous and in memory (`Quota::charge`, on every datagram's path); a background task writes it to SQLite every `FLUSH_PERIOD` (5 s) via `Quota::flush`.
- With `COROOM_RELAY_QUOTA_GB_PER_MONTH > 0`, the current month's total (stored plus pending) is compared with the quota on every charge: when exhausted, `charge` returns `false` and the relay cuts the room; new rooms of that host are created without relay (`Quota::exceeded`).
- Internal state: first day of the tracked month (totals reset when the month rolls over), month total per user (stored at load + charges since), pending bytes per (user, day).

| Item | Meaning |
|---|---|
| `Quota::new(db, quota_bytes)` | Accounting over `db`; `None` means unlimited. |
| `quota_bytes()` | Monthly quota in bytes. |
| `load(user)` | Loads the user's month total from the database (plus pending) if not yet in memory. |
| `month_total(user)` | Current month total (loaded + pending). |
| `exceeded(user)` | Whether the user already used up the month's quota (call `load` first). |
| `charge(user, bytes)` | Charges bytes today; `false` if this exhausts the quota. A poisoned lock never cuts (returns `true`). |
| `pending_today()` | Unflushed bytes of today, all users. |
| `pending_of(user)` | Unflushed bytes of one user per day. |
| `pending_between(first, last)` | Unflushed bytes of everyone per user within a day range. |
| `flush()` | Writes pending bytes to the database; failed writes are put back and retried on the next flush. |

## avatar
Validation of user-uploaded avatars (`PUT /api/v1/me/avatar`).
- The client sends a square PNG of at most `AVATAR_SIDE_MAX` pixels per side. The server never stores or serves the received bytes as they are: it decodes them under limits (body size `AVATAR_MAX_BYTES`, dimensions read from the header before any allocation, decoder memory), keeps only the pixels of the first frame and re-encodes them into its own PNG without ancillary chunks (text, profiles, metadata) or animation. The version is `avatar_version` (SHA-256 based) over that new PNG.
- Decoder memory limit: largest frame in 16-bit RGBA (`side² × 8`) plus 64 KiB slack for the chunks it decompresses (which are ignored anyway).
- The dimensions come from the first chunk, which must be a 13-byte `IHDR`, before the decoder reads anything else: a header asking for gigabytes is rejected without allocating or inflating.
- Decoding reads up to `IEND`: a truncated file is rejected even if all pixels are present.
- Output: 8-bit RGB if every pixel is opaque, else 8-bit RGBA; high compression. Re-validating the server's own PNG is stable (same bytes, same version).

| Item | Meaning |
|---|---|
| `AvatarError::TooLarge` | More than `AVATAR_MAX_BYTES` ("the avatar is larger than N KiB"); the API maps it to 413 `too_large`. |
| `AvatarError::NotPng` | Missing PNG signature ("the avatar must be a PNG image"). |
| `AvatarError::Dimensions { width, height }` | Not square or side outside `AVATAR_SIDE_MIN..=AVATAR_SIDE_MAX`. |
| `AvatarError::Invalid(why)` | Damaged or unreadable PNG ("the avatar PNG is not valid: …"). Others map to 400 `invalid_avatar`. |
| `Avatar { png, version, side }` | Server-encoded PNG, its version, side in pixels. |
| `validate(bytes)` | Validates and returns the re-encoded avatar. Never panics on any input. |

## routes
HTTP routes shared by the HTTP/3 and TCP stacks. Both stacks turn each request into a `Request` (method, path, query, `Authorization` and `If-None-Match` headers, a body of at most `body_limit` bytes, client IP) and return what `dispatch` gives: `/health`, `/version`, the admin UI `/admin` (`crate::admin`) and the API `/api/v1` (`crate::api`). `GET /` redirects (303) to `/admin/`.

| Item | Meaning |
|---|---|
| `SERVER_NAME` | `coroom-server`, in `GET /version`. |
| `SERVER_VERSION` | Cargo package version, in `GET /version`. |
| `CONTENT_TYPE_JSON` | `application/json`. |
| `MAX_BODY` | 64 KiB request body limit. |
| `body_limit(method, path, headers)` | `MAX_BODY`, except the avatar upload (`PUT /api/v1/me/avatar`, trailing `/` allowed, with `Authorization: Bearer`) which gets `AVATAR_MAX_BYTES`; without a token it keeps the normal limit because the answer is 401 anyway. Both stacks check it before reading the body. |
| `Request` | Parsed request; `get(path)` builds a bare GET from 127.0.0.1 (tests); `query_param(name)` returns a query value (`""` for a key without `=`). Crate-internal `from_parts` builds it from `http` parts and canonicalises the IP. |
| `dispatch` (crate) | Resolves a request so both stacks answer identically. |

`GET /version` JSON: `name`, `version`, `protocol` (`PROTOCOL_VERSION`), `source` (server source code URL, AGPL §13, `COROOM_SOURCE_URL`).

`GET /health` JSON: `status` (`ok`), `udp_reachable` (result of the UDP self-check against `COROOM_PUBLIC_HOST`, `null` until the first run), `udp_checked_at` (RFC 3339), `users` (registered users), `rooms` (open signalling rooms), `relay_bytes` (bytes forwarded since start), `relay_bytes_today` (bytes forwarded today UTC, all users: stored + pending), `relay_rooms` (bytes per active relay room, descending, unidentified).

## routes::response (re-exported as `routes::{Response, HSTS, API_HEADERS}`)
| Item | Meaning |
|---|---|
| `Response { status, content_type, headers, etag, body }` | Reply; `etag` is the only non-static header. |
| `HSTS` | `strict-transport-security: max-age=31536000` on every response: the server only speaks TLS (HTTP/3 and HTTP/2 over TLS), so browsers must never try plain HTTP for this name. No `includeSubDomains`: the operator may run other services under the same domain. |
| `API_HEADERS` | On every API response: `cache-control: no-store`, `x-content-type-options: nosniff`, `content-security-policy: default-src 'none'; frame-ancestors 'none'`, `x-frame-options: DENY`, `referrer-policy: no-referrer`, HSTS. No CORS: routes accept no cross-origin requests; the session travels in `Authorization`, never in cookies. |
| `Response::json(status, body)` | JSON reply; if serialisation ever failed (API types are plain structs, so it cannot) it answers 500 `{}` instead of aborting. |
| `Response::error(status, code, message)` | `{ "error": code, "message": text }`. |
| `Response::not_found()` | 404 `not_found`, "that route does not exist on this server". |
| `too_large()` / `timeout()` (crate) | 413 `too_large` "the request is too large" / 408 `timeout` "the request took too long to arrive". |

## http3
QUIC connections of the server: HTTP/3 (`h3`, with WebTransport for signalling). Relay frames never get here: the socket hook (`crate::relay::Relay`) consumes them first.
- `serve` (crate): accepts QUIC connections until shutdown, then closes the endpoint (code 0, reason `shutdown`) and gives peers up to 2 s to receive the close.
- Handshake then dispatch by negotiated ALPN: `h3` is served; anything else is closed with code `0x0178`, reason `unsupported ALPN`.
- HTTP/3 settings: WebTransport, extended CONNECT, datagrams, at most one WebTransport session, GREASE. Building the h3 connection also fails when the client closes immediately after connecting (the UDP self-check); that is logged at debug.
- An extended CONNECT with protocol `webtransport` on `SIGNAL_PATH` becomes the signalling session; on any other path it gets 404. Other requests go to `dispatch`.

## http3::session
- `/signal` WebTransport session: the first bidirectional stream is the signalling stream (`Hub::run`); further bidi streams are ignored (one signalling stream per session); HTTP requests inside the session get 404.
- If the server ended the session (rejection, kick), it waits up to `LINGER` (3 s) for the client to close so the last messages (the `Error`) arrive. If the client left, the signalling task ends by itself on the failed read, removing the peer from the room; it is aborted after `LINGER`.

## http3::request
- `reply_status`: header-only reply with a status.
- Body read up to the route's `body_limit`; larger bodies are drained and answered 413 `too_large`; an invalid body drops the request.
- Response: status, content type, extra headers, `ETag`, then the body.

## tcp
TCP stack: HTTP/2 and HTTP/1.1 over TLS (`tokio-rustls` + `hyper`) with `Alt-Svc` pointing to HTTP/3.
- With TLS (default) each connection handshakes with the `CertResolver` shared with QUIC and is served HTTP/2 or HTTP/1.1 by ALPN using the common routes. `COROOM_TCP_PLAIN=true` (development only) serves the same without TLS.

| Item | Meaning |
|---|---|
| `HANDSHAKE_TIMEOUT` | 10 s for the TLS handshake. |
| `HEADER_TIMEOUT` (pub, via `tcp_limits`) | 10 s for the headers of each HTTP/1.1 request, also between requests of a kept-alive connection (`docs/development/security.md`, finding S-4: without it, a client sending headers byte by byte held the connection forever). |
| `BODY_TIMEOUT` (pub) | 20 s for a request body (at most `routes::body_limit`: 64 KiB, or the avatar); late bodies get 408 `timeout`, oversized ones 413 `too_large`. |
| `HTTP2_KEEP_ALIVE` | 30 s HTTP/2 `PING` interval and timeout: an unresponsive HTTP/2 connection is closed. |
| `MAX_TCP_CONNECTIONS` (pub) | 1024 simultaneous TCP connections; extra ones are closed right after accept. |
| `alt_svc_value(port)` (pub, re-exported at crate root) | `h3=":PORT"; ma=86400` (HTTP/3 advertised for one day). |
| `serve` (crate) | Serves until shutdown, then gives in-flight responses 2 s before aborting them. |

## probe
UDP self-check for `/health` (`udp_reachable`, `udp_checked_at`).
- At start and every `PROBE_PERIOD` (600 s) the server attempts a QUIC handshake (ALPN `h3`, TLS 1.3 only) with itself at `COROOM_PUBLIC_HOST:COROOM_PUBLIC_UDP_PORT`, bounded by `PROBE_TIMEOUT` (3 s), and only counts it as success if the answering certificate is its own (SHA-256 fingerprint match), so another server answering at that address does not count. A NAT without hairpinning (no loopback to its own public IP) can yield `false` even though it works from outside. The connection is closed with reason `self-check`.

| Item | Meaning |
|---|---|
| `UdpStatus::get()` | `(udp_reachable, udp_checked_at)` of the last run. |
| `OwnCertificate` | rustls verifier that accepts only the server's own certificate; TLS 1.2 signatures refused, TLS 1.3 verified with the aws-lc-rs algorithms. |
| `check(host, port, resolver)` | One attempt; `true` if the server reaches itself over UDP. |
| `Endpoints` | Client endpoints of the self-check, one per address family, created on first use and reused: each `quinn::Endpoint` reserves receive buffers and creating one per check raised the server's resident memory by a few MB every 10 minutes (found by the long-running test: 80 checks, +27 MB before vs +2 MB after). |
| `check_with(endpoints, …)` | Like `check`, with reused endpoints. |
| `run(status, host, port, resolver, stop)` | Checks at start and every `PROBE_PERIOD` until `stop` changes. |

## fuzzing (feature `fuzzing`)
Harness for `fuzz/`: route dispatch, signalling and relay frames against a complete server state (SQLite in a temporary directory, self-signed certificate, relay and quotas) but **without network**, so every fuzzer input resolves in memory. The only socket is a localhost UDP one through which the relay answers and forwards (to loopback addresses where nobody listens). Not part of the normal server.

| Item | Meaning |
|---|---|
| `DEV_TOKEN` | Harness development token (dummy). |
| `ADMIN_PASSWORD` | Harness administrator password (dummy). |
| `METHODS` | Methods chosen by the first byte of a fuzz request: GET, POST, PATCH, DELETE, PUT. |
| `Harness::new(dir)` | Builds the state with data in `dir`, grants relay tokens for host and guest of room 1, creates the first admin and logs it in. Error `Config("no randomness available")` if token generation fails. |
| `open_rooms()` / `admin_token()` | Open signalling rooms / the admin web session token. |
| `request(method, path, auth, body)` | Dispatches a request (path may carry `?query`, `auth` becomes `Bearer`); returns status and body. |
| `signal(authenticate, bytes)` | One signalling session over an in-memory duplex that receives `bytes` (preceded by a valid development `Auth` if `authenticate`) and closes; returns the decoded server replies (5 s bounds). |
| `relay_source(index)` | Source address of relay frames: one of four loopback addresses (127.0.0.2..5) on the discard port 9, so whatever the relay sends there is lost. |
| `relay_frame(from, bytes)` | Feeds a relay frame as if from the network; `true` if the relay consumed it (otherwise it would go to QUIC). |
| `relay_bind(from, guest)` | Binds `relay_source(from)` as host or guest with a valid `Bind` (current-epoch cookie, MAC with its token). |
| `relay_bound()` | Number of bound relay peers. |

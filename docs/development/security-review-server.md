# Security review: server and API

Part of the security review of Coroom; the entry point, summary and threat model are in
[`security.md`](security.md). This file holds §2.7–§2.9 and §2.14 of the review by layer. The rest
of §2 is in [`security-review.md`](security-review.md) (§2.1–§2.6) and
[`security-review-code.md`](security-review-code.md) (§2.10–§2.13).

### 2.7 Rate, size and time limits

| Where | Limit |
|---|---|
| Login | 5 failures per minute per account and per IP (`too_many_attempts`) |
| Room codes | 10 non-existent codes per minute per account (or per session without accounts) (**S-3**) |
| HTTP body | 64 KiB (HTTP/3 and TCP), except `PUT /api/v1/me/avatar`: 320 KiB; 20 s to arrive in full over TCP (**S-4**) |
| Avatars | Square PNG of 16 to 256 pixels per side; the header is read before reserving and the decoder has a memory cap (§2.14) |
| HTTP/1.1 headers | 10 s per request, also between requests (**S-4**); HTTP/2 `PING` every 30 s |
| TCP connections | 1,024 at once (**S-4**); TLS handshake within 10 s |
| QUIC | `idle_timeout` 15 s, `keep_alive` 5 s; streams per connection from `quinn` |
| Signalling | `Auth` within 10 s; messages of 256 KiB at most (**S-2**); 256 queued per session, which is closed if it fills up |
| Peer-to-peer messages (control) | 1 MiB (cursor with its image) |
| Media (receiver) | 64 open groups per track and 131,072 reserved objects in total; repairs per group ≤ objects (**M-1**) |
| Input | 64 events per message; bounded stream frames |
| Chat | 2,000 characters and 8,000 bytes per message, no control characters except line feed and tab; 10 messages every 10 s per person (the host discards the rest; the client warns beforehand with "You're going too fast"); 50 history messages, only in the host's memory; 64 messages waiting for a new epoch on the guest |
| Relay | Monthly quotas per account, limit per guest and direction (`COROOM_RELAY_MAX_KBPS`, token bucket), guests per room; it only forwards between the host and the guests of a room; no response is larger than the request (the `Allocate` is padded to the size of the `Challenge`) and the stateless binding cookie proves that the peer receives at its address before creating anything; the token does not travel (its id and HMAC-SHA-256 signatures do) |

### 2.8 Administration (`/admin`) and HTTP headers

- **CSRF**: there are no cookies. The web session token lives in `sessionStorage` (it is wiped when
  the tab closes) and travels in `Authorization: Bearer`; a foreign site cannot make the browser
  send it, and the API does not answer CORS (no `Access-Control-Allow-*`), so it cannot read
  responses either. The interface uses neither `innerHTML` nor `localStorage`.
- **Headers** of the page: strict `Content-Security-Policy` (`default-src 'none'; script-src
  'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none';
  form-action 'none'; frame-ancestors 'none'`), `X-Frame-Options: DENY`,
  `Referrer-Policy: no-referrer`, `X-Content-Type-Options: nosniff`, `Cache-Control: no-cache` and
  `Strict-Transport-Security: max-age=31536000` (**H-1**). The API adds `Cache-Control: no-store`,
  an empty CSP, `X-Frame-Options`, `Referrer-Policy` and HSTS.
  Tests: `the_admin_page_has_every_security_header_and_no_cookies`,
  `errors_have_code_and_spanish_message`, `slow_headers_are_cut_and_normal_requests_still_work`.
- The `/api/v1/admin/*` routes require an administrator session; the last administrator cannot be
  disabled or demoted.

### 2.9 Logging without secrets

`apps/server/tests/logging.rs` starts the server with **all** of Coroom's logging at `trace` (and the
other crates at `debug`), creates the administrator, registers a user, logs in with the challenge,
opens signalling, fails a password and changes another, and checks that the logged text contains no
password and no token. With `COROOM_LOG_TEST_FILTER=trace` (all crates at `trace`, 218 KB of log)
neither: `h3`, `hyper`, `rustls` and `sqlx` do not log headers or parameters. In production the
default filter is `info`.

### 2.14 Avatars

Each user can upload an image (`PUT /api/v1/me/avatar`, `DELETE` to remove it). It is the only thing
the server stores as a user chooses it and serves to others, so it never serves the bytes that
arrive:

- **Validation** (`apps/server/src/avatar.rs`): 320 KiB at most (the HTTP stack cuts earlier with
  413, and only admits that size if the request carries `Authorization: Bearer`; without a token,
  the normal 64 KiB limit), PNG signature, width and height read from the header and checked
  (square, 16 to 256 px) **before** reserving the pixels, and the decoder with a memory cap. Of the
  first frame only the pixels are kept, which are re-encoded into a PNG of its own without
  auxiliary chunks (text, EXIF, color profiles, animation). If anything fails, 400
  `invalid_avatar` and nothing changes.
- **Version**: the 53 high bits of the SHA-256 of the server's own PNG (it fits in a JSON number).
  It travels in `User`, `Friend`, `Joined`/`PeerJoined`, in the room members and in the `Avatar`
  signalling notice (to friends, to whoever shares a room with the user and to the user's own
  sessions). It is also the `ETag` of the download. The notice carries the version in the database
  when it is sent, one at a time, so two uploads in a row never leave anyone with the second to last.
- **Bounded notices**: uploading the same image again neither writes nor notifies, and each account
  can change its avatar 10 times per minute (`429` afterwards); friend requests, 10 per minute, and
  only the first to each person notifies (`FriendRequested`). So nobody fills another's signalling
  queue (256 messages, which closes their session when full) by means of notices.
- **Moderation**: the avatar of a disabled account is not served, and the administrator removes it
  from `/admin` ("Remove avatar", `DELETE /api/v1/admin/users/{id}/avatar`), with the same notice.
- **Who sees it**: `GET /api/v1/users/{id}/avatar` works with **any session** of the server, not
  only between friends: in a room there are guests who are not friends with each other and have to
  see each other. It is the same scope as the display name. User ids are sequential, so anyone with
  an account can download all the avatars of their server; without an account, nothing (401). It is
  served with `Cache-Control: private, no-cache`, `X-Content-Type-Options: nosniff` and a CSP that
  lets nothing run.
- **In the client**: the chosen image is read with limits (40 MB, 12,000 px per side, decoder memory
  cap, PNG, JPEG or WebP with its EXIF orientation), cropped to the central square and reduced to
  256 px before uploading it; the EXIF does not leave the machine. What is downloaded is decoded
  again with limits and its SHA-256 is checked to give the requested version, also what is read
  from the disk cache (`avatars/` in the data directory, 400 files at most).
- The fuzzing target `server_avatar` covers the validation ([§3](security-findings.md#3-fuzzing)),
  and `server_api` the route.

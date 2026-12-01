# coroom-server: tests, tests: `tests/common, tests: `http3, tests: `avatars, tests: `hardening, tests: `logging

## tests (rationale kept from comments)
- accounts: real server (ephemeral ports, temporary SQLite): first admin, login with device challenge (valid and invalid signature), attempt limit, invitations (single use, expiry, revocation, `admin` registration mode), friends and presence, room invitations only between friends, signaling rejecting tokens of another device, monthly relay quota with `QuotaExceeded`, administration, `/health` and `backup`.
- Same device signing out of ana and into bea: the identity moves to bea, ana's session on it ends; signing back into ana returns it.
- The web UI is admin only; bad credentials get a uniform answer. A new device token replaces the previous one; logout revokes it.
- Ask to join: a friend sees the other has an open room (`Activity`), asks to join, the host invites or declines; non-friends or no room cannot. On authentication only activity other than idle is announced.
- Quota test: 100 kB per month; the relay does not terminate QUIC, so it cannot close the connection: it drops it (stops forwarding, answers unknown on the next packet; the binding cannot be redone). What does not arrive is the QUIC handshake and packet headers; overshoot is the last batch forwarded before charging.
- Deleting an account closes its open session, it cannot sign in, disappears from friend lists and its name is free; the admin cannot delete themselves so there is always an admin.
- Friend requests reach the recipient live; repeating one does not notify again; each account is capped per minute, also for unknown names (so usernames cannot be enumerated).

## tests: `tests/common` (shared helpers)

Real server on ephemeral ports with temporary SQLite and accounts.
- `TIMEOUT` (10 s per step), `PASSWORD` (fictitious, shared by all test accounts), `ADMIN` (`admin`).
- `Running { url: https://127.0.0.1:port, trust: certificate fingerprint, tcp: TLS TCP address, config, dir }`:
  `stop()` stops and waits, returns the data dir; `api()` sessionless client; `api_with(token)`; `admin()` creates
  the first admin and returns a client with its web session; `user(admin, name)` creates `name` (display name
  `"{name} (test)"`) and logs in from a new identity (device name `"test device"`); `login(name)`;
  `signal(identity, token)` opens signalling.
- `config(dir)`: `127.0.0.1` on ephemeral ports, self-signed with TLS over TCP, public host `127.0.0.1`.
- `start(adjust)`, `start_with(config, dir)`, `next(signal)`, `next_matching(signal, pick)` (skips non-matching).

## tests: `http3`

Starts the server on ephemeral ports and checks `/health` (all fields) and `/version` over HTTP/3 (`quinn` + `h3`
client trusting only the generated self-signed certificate, ALPN `h3`, TLS 1.3) and over TCP+TLS (HTTP/2 with
`hyper` + `tokio-rustls`), including `Alt-Svc`, 404 JSON, and that `/admin` is served by both stacks. Uses `[::1]`
first and falls back to `127.0.0.1` without IPv6 (some CI containers). The QUIC client binds the unspecified address
of the same family, like `coroom-transport`: on Windows a QUIC socket bound to `[::1]` fails (WSAEINVAL).
`http3/clients.rs` holds `Http3Client`, `TcpClient`, `Reply` (status, alt-svc, content type, JSON, text).

## tests: `avatars`

With the real server: upload (server validates and re-encodes), size limit, invalid images, download with `ETag`
(`If-None-Match` → 304), version in `/me`, in friends, in the `Avatar` notice and in `Joined`/`PeerJoined` (also
between non-friends sharing a room, also when changed with the room open), removal; bounded notices (same image does
not notify, cap of changes per minute → 429 `too_many_requests`, per account) and admin moderation
(`DELETE /admin/users/{id}/avatar`; a disabled account shows no avatar).
- Without a session nothing is seen or uploaded; without a token not even an avatar-sized body is read (413).
- Bodies over `AVATAR_MAX_BYTES` are cut by both HTTP stacks before being read whole (413).
- Invalid-image cases use a separate account so they do not spend the per-minute changes of the main one.
- Files: `avatars/support.rs` (`Account`, PNG generator, raw call helpers), `avatars/profile.rs` (validation,
  upload, versioning), `avatars/room.rs` (room visibility, removal, moderation).

## tests: `hardening`

TCP stack timeouts (`docs/development/security.md`, finding S-4): a client that sends request headers and never finishes them
(or keeps the connection open without asking) is disconnected after `HEADER_TIMEOUT` (10 s); a normal request still
works and carries HSTS. Uses plain TCP (`COROOM_TCP_PLAIN`, development mode) to write the request by hand.

## tests: `logging`

Log without secrets (`docs/development/security.md`, "Server" layer): with all coroom logging at `trace` (other crates at
`debug`) while creating the admin, creating a user, logging in with the device challenge, opening signalling,
failing a password and changing another, the log contains no password, session token or challenge signature, and
does contain the server's user-creation record (target `coroom_server::admin`, field `user=2`).
`COROOM_LOG_TEST_FILTER=trace` repeats it with every crate at `trace` (`h3` and `rustls` at `trace` log neither
headers nor keys). The subscriber is global (server tasks run on other threads), so the file has a single test.

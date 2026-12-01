# coroom-server

## overview

Self-hosted coroom server (`coroom-server`). One binary (`docs/development/architecture-stack.md` and §4) with two stacks that share the same routing logic (`routes::dispatch`):

- The UDP port (`COROOM_BIND_UDP`), demultiplexed by the first byte of each datagram:
  - **QUIC** `h3`: HTTP/3 with `quinn` + `h3` (`/health`, `/version`, the `/api/v1` API and `/admin`) and **signaling** over WebTransport at `/signal` (`h3-webtransport`, `signal`);
  - the forwarding **relay** frames, which copy packets of peer connections without terminating them, with quotas and a per-guest limit (`relay`, `quota`).
- **HTTP/2 and HTTP/1.1 over TLS** on the TCP port (`COROOM_BIND_TCP`, `tcp`), with an `Alt-Svc` header advertising HTTP/3; without TLS only with `COROOM_TCP_PLAIN=true` (development).

Accounts in SQLite (`db`) with Argon2id, session tokens and device challenge (`auth`), the API (`api`) and web administration (`admin`), friends and presence, relay quotas (`quota`), the operator's or a self-signed certificate (`tls`) and the UDP self-check (`probe`). Rooms stay in memory while the host is connected. The development token `COROOM_DEV_TOKEN` remains as an explicit development mode.

Crate-root items:
- `tcp_limits`: re-exports `BODY_TIMEOUT`, `HEADER_TIMEOUT`, `MAX_TCP_CONNECTIONS` of the TCP stack, public for tests and documentation.
- Re-exports: `Config`, `TlsMode`, `ServerError`, `Server`, `TlsMaterial`, `alt_svc_value`, `open_database`, `migrate`, `backup`, `reset_password`.
- `ServerState` (crate-private): state shared by both stacks (config, db, auth, hub, relay, quota, certs, UDP status, local UDP/TCP addresses). `public_udp_port()` / `public_tcp_port()`: `COROOM_PUBLIC_*_PORT`, or the local port when it is `0`.

## Modules

- [core](server/core.md): `error`, `commands`, `server`, `server::run`, `config`, `config::options`, `Cargo.toml`, `main`
- [api](server/api.md): `api`, `api::reply`, `api::session`, `api::login`, `api::me`, `api::avatar`, `api::friends`
- [admin](server/admin.md): `admin`, `admin::users`, `admin::invitations`, `admin::status`, `admin static UI`
- [tls](server/tls.md): `tls`, `tls::pem`, `tls::der`
- [signal](server/signal.md): `signal`, `signal::state`, `signal::inner`, `signal::deliver`, `signal::hub`, `signal::presence`, `signal::requests`, `signal::create`, `signal::join`, `signal::members`, `signal::authenticate`, `signal::dispatch`
- [signal-2](server/signal-2.md): `signal::session`
- [relay](server/relay.md): `relay`, `relay::server`, `relay::state`, `relay::bucket`, `relay::binding`, `relay::forward`, `relay::hook`
- [db](server/db.md): `db`, `db::error`, `db::rows`, `db::users`, `db::avatars`, `db::devices`, `db::sessions`, `db::invitations`, `db::friends`, `db::usage`
- [auth](server/auth.md): `auth`, `auth::password`, `auth::token`, `auth::names`, `auth::state`
- [tests](server/tests.md): `tests`, `tests: `tests/common`, `tests: `http3`, `tests: `avatars`, `tests: `hardening`, `tests: `logging`
- [http](server/http.md): `clock`, `quota`, `avatar`, `routes`, `routes::response`, `http3`, `http3::session`, `http3::request`, `tcp`, `probe`, `fuzzing`

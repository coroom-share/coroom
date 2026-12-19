# coroom-server: error, commands, server, server::run, config, config::options, Cargo.toml, main

## error

`ServerError`: error while starting or serving.

| Variant | Meaning |
|---|---|
| `MissingSetting(name)` | A configuration variable required by the chosen TLS mode is missing. |
| `Config(String)` | Option combination that cannot work. |
| `Database(String)` | Database error. |
| `IncompleteSelfSigned(path)` | Only one of the two self-signed certificate files exists (the path is the missing one). |
| `Pem(path, reason)` | A PEM file could not be read or does not hold what was expected. |
| `Tls(String)` | TLS configuration error. |
| `Io { action, target, source }` | I/O error on a file or socket: what was being done, on which file/address, system error. `source()` returns the io error. |

## commands

CLI subcommand entry points.
- `open_database(config)`: opens the database at `config.database_path()` and applies migrations.
- `migrate(config)`: `coroom-server migrate`: applies migrations and exits.
- `backup(config, path)`: `coroom-server backup PATH`: online, consistent copy of the database to `path`.
- `reset_password(config, username, password)`: `coroom-server admin reset-password USERNAME`: validates and sets a new password (Argon2 on a blocking thread) and closes the user's sessions. Error `Config` if the user does not exist.

## server

`Server`: server with its sockets already open, ready for `run`.
- `SIGNALING_TARGET_KBPS = 1000`: bitrate used to size the datagram queue of server connections (signaling only: the relay does not terminate QUIC).
- `ipv4_fallback(addr)`: the IPv4 address equivalent to `[::]:port`, for systems without IPv6 (containers, kernels with IPv6 disabled). Only used if binding the requested address fails; if the failure is something else (port in use, permissions) the IPv4 bind fails too and the original error is reported. Only the IPv6 wildcard falls back.
- `Server::bind(config)`: rejects a negative/non-finite `COROOM_RELAY_QUOTA_GB_PER_MONTH`; opens the database, gets the certificate and opens UDP and TCP sockets. With port `0` the OS picks one; `udp_addr()`/`tcp_addr()` return the real ones.
  - QUIC uses the same transport config as clients (MTU, keep-alive, datagram buffers); server connections are signaling only and use `quinn`'s standard controller.
  - The relay is the UDP socket hook: it handles its frames before they reach `quinn`.
  - The UDP socket uses the clients' enlarged buffers (`SO_RCVBUF`/`SO_SNDBUF` of 8 MB, forced past `net.core.rmem_max`/`wmem_max` with the `NET_ADMIN` capability the Compose file adds, else whatever the OS grants; see `deploy/README.md`). With the default 208 KB the relay lost whole bursts (an intra frame from the host arriving while several guests request retransmissions).
  - Warns when TCP runs without TLS and when `COROOM_DEV_TOKEN` is set (signaling accepts that token without an account; not for public servers).
- `udp_addr()`: real HTTP/3 UDP address. `tcp_addr()`: real HTTP/2 / HTTP/1.1 TCP address. `fingerprint()`: SHA-256 hex of the certificate in use. `certificates()`: the certificate resolver (to check hot swapping).

## server::run

- `Server::run(shutdown)`: serves both stacks until `shutdown` completes, then closes them cleanly (aborts background tasks, flushes the quota, closes the database). Logs the startup; if there is no administrator, logs the `https://host[:port]/admin` URL to create one.
- Background tasks: quota-cut watcher of the hub; maintenance loop (quota flush every `quota::FLUSH_PERIOD`, purge of expired sessions every hour); UDP self-check (`probe::run`).

## config

Server configuration from command line and `COROOM_*` environment variables, and the `coroom-server` subcommands (`serve`, `backup`, `admin reset-password`, `migrate`).

- `TlsMode`: `self-signed` (generates a self-signed certificate for `COROOM_PUBLIC_HOST` and stores it in `COROOM_DATA_DIR`; development only) or `files` (PEM certificate and key from `COROOM_TLS_CERT` and `COROOM_TLS_KEY`).
- `Registration`: `admin` (only the administrator creates users) or `invite` (also single-use invitation codes).
- `ServerCommand`: `serve` (default), `backup PATH` (online consistent copy; PATH must not exist), `admin` (console administration to recover access), `migrate`.
- `AdminCommand::ResetPassword { username, password_stdin }`: new password for USERNAME (asked without echo, or one line from stdin) and closes their sessions.
- `SOURCE_URL`: coroom repository, default of `COROOM_SOURCE_URL`. `GB = 1e9` bytes.
- `Config::self_signed(bind_udp, bind_tcp, data_dir)`: development config with a self-signed certificate in `data_dir`, TLS over TCP, invitations, no dev token, public ports = local (`0`). For tests and embedding; the binary uses `Parser::parse`.
- `quota_bytes()`: monthly quota in bytes (`None` = unlimited; at least 1 byte when positive). `database_path()`: `data_dir/DATABASE_FILE`.

## config::options

`Config` (clap `Parser`); each option is a flag or its env variable. Help uses clap's English labels (`[env: ...]`, `[default: ...]`); `COROOM_DEV_TOKEN` hides its env value.

| Option / env | Default | Meaning |
|---|---|---|
| `COROOM_BIND_UDP` | `[::]:4433` | HTTP/3, WebTransport signaling and relay |
| `COROOM_BIND_TCP` | `[::]:8443` | HTTP/2 and HTTP/1.1 with TLS |
| `COROOM_TCP_PLAIN` | false | dev only: TCP without TLS |
| `COROOM_PUBLIC_HOST` | localhost | public name, goes in the certificate |
| `COROOM_SOURCE_URL` | `SOURCE_URL` | the server is AGPL-3.0-or-later: whoever modifies it and offers it over the network must publish its code (§13); this link, in `GET /version` and `/admin`, is how |
| `COROOM_PUBLIC_UDP_PORT` | 443 | public UDP port (Docker-published; Alt-Svc and self-check); 0 = local |
| `COROOM_PUBLIC_TCP_PORT` | 443 | public TCP port; 0 = local |
| `COROOM_TLS_MODE` | self-signed | certificate source |
| `COROOM_TLS_CERT` / `COROOM_TLS_KEY` | none | PEM (full chain) / private key for `files` |
| `COROOM_DATA_DIR` | `./data` | database and self-signed certificate |
| `COROOM_DEV_TOKEN` | none | signaling dev token (dev mode, alongside accounts) |
| `COROOM_REGISTRATION` | invite | user sign-up |
| `COROOM_MAX_GUESTS_PER_ROOM` | 8 | guests per room |
| `COROOM_RELAY_ENABLED` | true | relay on/off |
| `COROOM_RELAY_QUOTA_GB_PER_MONTH` | 0 | monthly relay quota per host user, GB (10^9, decimals); 0 = unlimited |
| `COROOM_RELAY_MAX_KBPS` | 0 | max bitrate per guest and direction (kbit/s), excess dropped; 0 = unlimited |

## Cargo.toml (coroom-server)
- Description: self-hosted coroom server: HTTP/3, WebTransport and QUIC relay on a single UDP port.
- License: the server is a network service under AGPL-3.0-or-later (see `LICENSE` in `apps/server`); the rest of the repository is Apache-2.0.
- Feature `fuzzing`: socket-free harness for `fuzz/` (`coroom_server::fuzzing`); not part of the normal binary.
- Dependency `png`: avatars are decoded with limits and re-encoded before they are stored.

## main (binary `coroom-server`)
- Reads the configuration (clap, `COROOM_*` variables), starts both stacks and shuts down cleanly on Ctrl+C or `SIGTERM` on Unix (what `docker stop` sends).
- Subcommands: `serve` (default), `backup PATH`, `admin reset-password NAME` (`--password-stdin` reads one line from stdin; otherwise prompts twice without echo and requires both entries to match), `migrate`.
- Log filter from `RUST_LOG`, default `info`; ANSI colours only on a terminal.
- `report_parse_error`: prints help/version as requested (exit 0); otherwise a short English error (unknown argument, unknown command, missing required argument, invalid value for X or its `COROOM_*` variable, invalid configuration) plus a hint to `--help`, exit code 2.
- User-visible texts: "Database up to date: PATH", "Backup written to PATH (restore it by stopping the server and putting it in the data directory as FILE).", "Password for \"NAME\" changed; their sessions have been closed.", "New password: ", "Repeat it: ", "the passwords do not match", "could not read the password[ (no terminal? use --password-stdin)]: ERR", "could not start: ERR", "could not listen for Ctrl+C/SIGTERM: ERR".

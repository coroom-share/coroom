# Deploying coroom-server

`coroom-server` is a single binary that terminates TLS itself
([stack](../docs/development/architecture-stack.md), [network](../docs/development/architecture-network.md)):

- over **UDP**, one socket with HTTP/3 (`h3`: the `/api/v1` API, `/admin`, `/health`, `/version`
  and WebTransport signaling on `/signal`) and the media relay, which forwards the packets of peer
  connections without decrypting them (like a TURN server);
- over **TCP**, HTTP/2 and HTTP/1.1 **with TLS** as a fallback (browsers and networks without
  UDP), announcing HTTP/3 with `Alt-Svc`.

Accounts, linked devices, invitations, friends and relay usage live in SQLite (`coroom.db`) inside
`./data`; rooms live in memory while the host is connected. The server never sees private keys or
content: media, input and voice are end-to-end encrypted. It needs no internet: it works the same
on a LAN, a VPN or exposed. It does not manage certificates: it uses yours or a self-signed one.
Variables, relay quotas, security and troubleshooting are in [`configuration.md`](configuration.md).

## Requirements

- A **name** the clients reach the server by, for example `coroom.example.com` (your DNS, the LAN
  or the VPN). It is the certificate's name and the clients' URL.
- A **certificate** for that name (full chain and key in PEM), or self-signed mode, where clients
  trust it by its fingerprint.
- Docker with Compose v2.
- Clients must reach **one UDP port** (HTTP/3, signaling and relay) and, recommended, **one TCP
  port** (`/admin` from a browser and the app's fallback when a network blocks UDP). Both default
  to 443 and change with `COROOM_PUBLIC_UDP_PORT` and `COROOM_PUBLIC_TCP_PORT` in `.env`; the same
  number for both keeps a single URL. For example with `ufw`:

  ```bash
  sudo ufw allow 443/udp
  sudo ufw allow 443/tcp
  ```

- No reverse proxy in front: WebTransport and the relay need direct UDP. A proxy would have to speak
  HTTP/3 and pass UDP; that is not the recommended setup.
- **Kernel UDP buffers**: the server asks for 8 MB receive and send buffers (a keyframe burst
  that does not fit is lost whole and the guest asks for another intra frame). Linux caps the usual
  request at `net.core.rmem_max` / `net.core.wmem_max` (208 KB by default); the Compose file adds
  `NET_ADMIN` to the container so the server forces the full 8 MB on its own socket, without
  touching the host. Without that capability (another orchestrator, an older Compose file) it asks
  the usual way; then raise the cap on the host:

  ```bash
  sudo sysctl -w net.core.rmem_max=8388608 net.core.wmem_max=8388608
  echo -e "net.core.rmem_max=8388608\nnet.core.wmem_max=8388608" | sudo tee /etc/sysctl.d/90-coroom.conf
  ```

  At startup the log says what the server got (`recv` and `send` in bytes, double what Linux
  reserves; `forced` when it used the capability) and warns when receive stays below 1 MB.

## Image

Each release that changes the server pushes the image to GitHub Container Registry for
**amd64**, **arm64** and **arm/v7** (a Raspberry Pi with a 32-bit system). A release that leaves
the server as it was has no image of its own: its notes name the image that still applies (the
last version that changed the server), and `latest` stays on it.

```
ghcr.io/coroom-share/coroom-server:X.Y.Z    # a specific version (recommended)
ghcr.io/coroom-share/coroom-server:latest   # the latest stable version
```

`docker-compose.yml` uses `ghcr.io/coroom-share/coroom-server:${COROOM_VERSION}`. Pin the version
in `.env`: clients and server must speak the same protocol version, not run the same release. To build the image yourself,
from the repository root: `docker buildx build -f deploy/Dockerfile -t
ghcr.io/coroom-share/coroom-server:X.Y.Z .` (cross-compiled: `--platform linux/arm64` or
`--platform linux/arm/v7` also work from an amd64 machine).

## First start

Only `docker-compose.yml` and `.env` are needed, in the same directory. Everything persistent lives
in `./data` next to them, used by the image's unprivileged user (uid 65532). In the default `files`
mode the certificate goes in `./data/certs`:

```bash
cd deploy
cp .env.sample .env        # edit .env: COROOM_PUBLIC_HOST, quotas…
mkdir -p data/certs
cp path/to/fullchain.pem path/to/privkey.pem data/certs/
sudo chown -R 65532:65532 data
docker compose pull
docker compose up -d
docker compose logs -f server
```

Compose reads `.env` and refuses to start without `COROOM_PUBLIC_HOST`. `./data` holds
`coroom.db`, `certs/` and, in self-signed mode, `server.crt` and `server.key`. The log shows both
binds, the TLS mode and the certificate fingerprint. Open **`https://coroom.example.com/admin`**
(with `:PORT` if not 443): the first time it asks to create the **administrator** (a name and a
password of at least 12 characters); after that the page requires a login.

### Certificate

The server reads the certificate at startup. When you renew it, copy the new files to
`./data/certs` and run `docker compose restart server` (open rooms drop; clients reconnect by
themselves). The certificate must be for `COROOM_PUBLIC_HOST`.

Without a certificate, `COROOM_TLS_MODE=self-signed`: the server generates one the first time and
keeps it in `./data`. Clients accept it by comparing the fingerprint they show with the one in the
log (`fingerprint=…`) or in `/admin` → Settings; browsers warn when opening `/admin`.

## Users and invitations

No open registration. From `/admin`:

- **Users**: create (name, display name, initial password), grant or remove administrator, reset
  the password (closes their sessions) and disable (they cannot sign in and their sessions close at
  once). At least one enabled administrator always remains.
- **Invitations** (with `COROOM_REGISTRATION=invite`, the default): single-use codes
  (`XXXX-XXXX-XXXX`) that expire after 72 h (configurable when created). The code is shown only on
  creation; your friend creates their account with
  `coroom login --server https://coroom.example.com --invitation XXXX-XXXX-XXXX`. With
  `COROOM_REGISTRATION=admin` only the administrator creates accounts.
- **Relay usage** per user and month, **active rooms** (counts and bytes only) and **settings**
  (TLS mode, certificate expiry, quotas, UDP self-check, version).

Everything is also in the API (`/api/v1/admin/...`). Each player signs in from their device with
`coroom login`: the app presents its identity's public key and signs a server challenge, which
links that **device** to the account. Only linked devices open signaling and the relay.

## Backups and updates

```bash
docker compose exec server coroom-server backup /data/backup-$(date +%F).db
```

An online, consistent SQLite copy (`VACUUM INTO`), valid with the server running; it lands in
`./data` on the host. To restore: stop the server, put the copy in place as `./data/coroom.db`
(deleting `coroom.db-wal` and `coroom.db-shm` if present) and start it. To recover a forgotten
administrator password: `docker compose exec -it server coroom-server admin reset-password admin`.
`coroom-server migrate` applies the migrations and exits (the server also does at startup).

To update, raise `COROOM_VERSION` in `.env` to the new release (the same as the clients) and run
`docker compose pull && docker compose up -d`. Database migrations apply at startup; clients and
server must speak the same protocol version (`GET /version`; signaling checks and explains it).

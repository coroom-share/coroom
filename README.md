# Coroom

Remote play with friends: a host shares a game and the guests play it from their own devices with
the lowest possible latency, with voice and chat in the room. Rust desktop client for Linux
(Wayland) and Windows, an Android guest, and a self-hosted Rust server with HTTP/3, WebTransport
and a QUIC relay. All content is end-to-end encrypted with MLS, SFrame and HPKE: the server cannot
see or hear it.

## Install

Releases are at <https://github.com/coroom-share/coroom/releases>, with checksums signed with
Sigstore.

- **Linux**: `flatpak install --user https://coroom-share.github.io/coroom/io.github.coroom_share.coroom.flatpakref`
  (signed repository; it updates itself).
- **Windows** (10 or 11, x64), in PowerShell:
  `irm https://github.com/coroom-share/coroom/releases/download/v1.0.0/coroom-install.ps1 | iex`
  installs it for your user without administrator rights; run it again to update. Or the portable
  `coroom-X.Y.Z-windows-x64.zip`, which updates itself, or the MSIX.
  The optional virtual gamepad driver (`coroomvhid-X.Y.Z-x64.zip` or `-ARM64.zip`) installs with
  its `install.ps1`.
- **Android** (9 or later, guest only): `coroom-X.Y.Z-android.apk`.
- **Server**: `cd deploy && cp .env.sample .env && docker compose up -d`
  ([operator guide](deploy/README.md)).

The app checks GitHub releases once a day and installs updates; both can be turned off in
Settings. Everything else works without internet.

## Build

```bash
cargo build
cargo run -p coroom-server
cargo run -p coroom
```

System packages, tests and the rules for contributing are in [`CONTRIBUTING.md`](CONTRIBUTING.md);
the design in [`docs/development/`](docs/development/architecture.md); third-party licenses in
[`docs/third-party.md`](docs/third-party.md).

## License

Apache-2.0 ([`LICENSE-APACHE`](LICENSE-APACHE)), except the server, `apps/server`, which is
AGPL-3.0-or-later ([`LICENSE-AGPL`](LICENSE-AGPL)): whoever runs a modified server must offer its
source to its users; `GET /version` and `/admin` link to it (`COROOM_SOURCE_URL`).

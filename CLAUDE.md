# CLAUDE.md

Coroom: remote play with friends. Rust desktop client (Linux Wayland, Windows), self-hosted Rust
server (HTTP/3, WebTransport, QUIC relay), end-to-end encryption with MLS, SFrame and HPKE, and an
Android guest.

Read before changing anything:
- [`CONTRIBUTING.md`](CONTRIBUTING.md): code rules, tests, build, commits, privacy.
- [`docs/guidelines.md`](docs/guidelines.md): product and UI rules.
- [`docs/development/design.md`](docs/development/design.md): visual design.
- [`docs/development/architecture.md`](docs/development/architecture.md): latency budget, driver
  fallbacks, crate layering.

Before a commit, run the checks listed under "Before a pull request" in `CONTRIBUTING.md` for what
you changed.

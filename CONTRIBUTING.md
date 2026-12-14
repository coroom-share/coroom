# Contributing to Coroom

These rules apply to every contributor, and CI checks them. Product and UI rules are in
[`docs/guidelines.md`](docs/guidelines.md), the visual design in
[`docs/development/design.md`](docs/development/design.md), and the architecture (latency budget,
driver fallbacks, crate layering) in [`docs/development/architecture.md`](docs/development/architecture.md).

## Change flow
- Every change starts from an issue and lives on a branch `change/<name>`; the pull request says
  `Closes #N` and targets `master`. It is merged only when every CI check is green.
- A fix explains, before touching code, why it is a defect, who needs it and which test covers it:
  a test that fails without the fix.
- A new screen, protocol message or dependency is discussed in its issue first; a new screen comes
  with a sketch, and its implementation is reviewed with a real screenshot.
- A rule change updates its document in the same pull request.

## Shape of the code
- **No comments in code**, in any language (Rust, Kotlin, C, shell, PowerShell, YAML, TOML, JS,
  CSS, WGSL, Fluent, Python, Dockerfile). Only the shebang, parser and linter directives are
  allowed. What a comment would explain goes to `docs/development/` or to `docs/specs/`. Checked
  by `scripts/no-comments.sh`.
- **At most 200 lines per file**, checked by `scripts/file-length.sh`. A file that would pass the
  limit is split by responsibility (state, update, events, one view per card, tests in `tests/`).
- Exempt from both checks (listed in `scripts/files.sh`): `vendor/`, `third_party/`, the generated
  `packaging/flatpak/ffmpeg-binding.rs`, the fuzz corpus and seeds, and `apps/server/migrations/`
  (applied migrations are immutable: each database stores their checksums). Lock files, generated
  package sources and license texts are exempt from the length check.
- Few files, each with one clear responsibility; the shortest readable syntax (closures,
  iterators, early returns, expression bodies).
- Less code always: remove parallel paths, layers and pieces almost nobody uses, not only
  duplicates and dead code. When adding, choose the form that leaves less code to maintain.
- Logic and state in the core; the UI is only a view.
- Errors carry their cause; no crash-on-error shortcuts outside tests.
- Each platform backend behind a trait and a Cargo `feature`; `cfg(target_os)` only inside the
  backend.

## Language
- Everything in the repository is in English: code, identifiers, program messages, commits, docs.
- User-facing text is internationalized: Fluent catalogs per screen in
  `apps/desktop/locales/en/` (source) and `apps/desktop/locales/es/` (hand-reviewed translation),
  used through `t!("id")` or `t!("id", name = value)`; Android strings in `res/values/` (English)
  and `res/values-es/`. `scripts/translations.sh` and the `l10n*` tests fail on missing
  translations, loose strings and unused ids. The desktop app follows the system locale (Spanish
  for `es`, English otherwise); see `docs/specs/desktop/l10n.md`.

## Rust
- Stable Rust, edition 2024, no `nightly`; the toolchain is pinned in `rust-toolchain.toml` and
  shared by CI, the Dockerfile and development. It is bumped when a new stable passes clippy.
- `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`.
- `unsafe` only in native backends. Its invariants go to `docs/development/unsafe.md`, keyed by
  function.
- No `unwrap()` or `expect()` outside tests: typed errors and `?`.
- Crate layering (architecture §5): `proto` and `crypto` depend on nothing in the workspace and do
  no IO; `transport` only on them; `session` orchestrates the rest; `ui` depends on nothing in the
  workspace; `apps/*` only on `session`, `render`, `transport` and `ui`.
- Dependencies: maintained, the newest option backed by a standard or an active project, exact
  versions (`=x.y.z`) in `[workspace.dependencies]` of the root `Cargo.toml`, crates use
  `workspace = true`, and `cargo deny check` passes.
- After touching dependencies, run `tools/check-locks.sh --fix` and commit every lock in the same
  commit: `Cargo.lock`, `fuzz/Cargo.lock` (a separate workspace, built in CI with `--locked`) and
  `packaging/flatpak/cargo-sources.json`. The `locks_are_up_to_date` test, the `pre-push` hook in
  `.githooks/` and a CI step check them. `cargo-sources.json` is regenerated with
  `python3 flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json`
  (`flatpak-builder-tools`, needs `aiohttp` and `tomlkit`).
- Enable the repository hooks once per clone with `git config core.hooksPath .githooks`:
  `commit-msg` refuses specific hardware models and AI attribution lines, `pre-push` runs
  `tools/check-locks.sh`.

## Tests
- Every function is documented in `docs/specs/` and tested; `scripts/specs.sh` checks that every
  public item and CLI command of a crate is named (in backticks) in `docs/specs/<crate>.md` or
  `docs/specs/<crate>/`. Unit tests next to the code,
  integration tests in each crate's `tests/`, `proptest` for wire formats and parsers (`proto`),
  `cargo-fuzz` targets in `fuzz/` for anything that reads network data (every crash becomes a
  regression test), `criterion` benches with thresholds in `crypto`.
- **Two classes of tests.** Functional ones (`assert!`) prove the app works and fail CI. Thresholds
  that depend on machine speed (latency, p95, fps, Mbit/s, gaps, real-time quotas) use
  `coroom_testkit::timing_assert!`, which warns without failing, always next to a functional
  minimum (it arrives and is whole). CI publishes the warnings under "Timing warnings";
  `COROOM_TIMING_STRICT=1` turns them into failures on a quiet machine. Wall-clock bounds scale
  with `common::load_factor()`.
- No fixed sleeps as synchronization: poll until a generous deadline.
- Every latency is measured: pipeline stages carry timestamps, and the budgets of architecture §2
  are checked by benches and tests, never estimated.
- `cargo nextest` groups in `.config/nextest.toml`: `realtime` (2 threads), `transport-media`
  (1 thread); `soak` and `qa_stream` are `#[ignore]`d; slow timeout 60 s × 5; the `ci` profile
  does not fail fast.
- GitHub runners have no GPU: GPU and video tests use lavapipe and software codecs and fail (never
  skip) when they are missing.
- A bug that cannot be reproduced is not declared fixed: write what was tried and add a log line
  naming the cause. Every fix comes with a test that fails without it.
- A UI is tested by using it live and looking at screenshots, not only with unit tests.

## Build

Linux needs the CI system packages:

```bash
sudo apt-get install libpipewire-0.3-dev libclang-dev pkg-config mesa-vulkan-drivers \
  libxkbcommon-dev libwayland-dev libva2 libva-drm2 libvpl2 libudev-dev cmake meson ninja-build nasm
tools/fetch-meson-wraps.sh
tools/fetch-ffmpeg.sh
cargo build
```

Windows: `tools/fetch-ffmpeg.ps1`, NASM and LLVM (`LIBCLANG_PATH`). Android guest:
`cargo ndk -t arm64-v8a -t x86_64 -P 28 --link-libcxx-shared -o packaging/android/app/src/main/jniLibs build --release -p coroom-android`,
then `gradle :app:assembleDebug` in `packaging/android`.

What the `tools/` scripts and root config files do: [`docs/development/tooling.md`](docs/development/tooling.md).

## Before a pull request

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo nextest run --workspace
cargo deny check
tools/check-locks.sh
scripts/no-comments.sh --changed master
scripts/file-length.sh --changed master
scripts/translations.sh
scripts/specs.sh
```

By area:
- **Crypto**: `cargo test -p coroom-crypto --features pq-sign` and the cost gates,
  `cargo test --release -p coroom-crypto -- --ignored`. A new domain label is registered in
  `crates/crypto/src/domains.rs`.
- **Network input**: extend its target in `fuzz/` and its seeds
  (`cargo test -p coroom-session --test fuzz_seeds -- --ignored`), and check that the targets
  build: `cargo check --manifest-path fuzz/Cargo.toml --target-dir target --bins`. Targets and
  seeds: [`docs/development/fuzzing.md`](docs/development/fuzzing.md).
- **Media or rate control**: `cargo test -p coroom --test matrix -- --nocapture`; with `tc` and
  `sudo`, `netem_matrix`.
- **Memory or threads**: `COROOM_SOAK_MINUTES=15 cargo test --release -p coroom --test soak --
  --ignored --nocapture`.
- **UI**: the named checks of the screens you touched, `cargo run -p coroom -- --check <unit>…`
  (`--check --list` lists them; screenshots in `COROOM_SHOTS_DIR`); never a wide pattern, never
  `--check` without a unit. `cargo test -p coroom --test shots` draws every screen, `--test focus`
  and `--test l10n` check focus order and catalogs.

## Continuous integration
- Checks run only on pull requests; `master` only builds and releases, so whatever reaches it
  produces a version and no check can stop it.
- `checks.yml` runs on every pull request and by hand (`workflow_dispatch`): Version (commit dates grow, the
  workspace version is valid and not lower than the latest tag, `scripts/changes.sh` picks the
  jobs the diff needs), workflow lint, static checks (format, file length, no comments, shards,
  shellcheck, translations, locks, `cargo deny`), clippy and the test shards on Linux and Windows,
  and the platform packages the diff touches. On a pull request, file length and comments are
  checked on the changed files; on a manual run, on the whole tree. It calls the platform
  workflows with `checks: true`, which adds their tests (the installer round trip, the installed
  driver, the Flatpak cargo sources); the release calls them without it.
- `scripts/test-shards.sh` holds the test shards, each under 20 minutes (30 on Windows, where the
  WebRTC module and the noise model add about 6 minutes when the build cache is cold: it is only
  saved from `master`); `check` fails if a package is in no shard. When a shard nears the limit,
  move a package.
- `release.yml` runs only on pushes to `master` and does only version, build, sign, package and
  publish. If the workspace version is newer than the latest tag, it builds the signed packages, drafts the release with an SBOM and Sigstore-signed checksums,
  pushes the server image only if, since the latest tag, the server's crates or locked packages
  (`cargo metadata` graph), the Dockerfile, toolchain, cargo config or release profile changed
  (`scripts/release.sh status`, tested by `scripts/release-tests.sh`), and publishes; otherwise it
  publishes nothing. Without a new image the notes name the one that applies.

## Running
- `cargo run -p coroom-server`: HTTP/3 on UDP 4433 and HTTP/2 with TLS on TCP 8443 (self-signed,
  development). `COROOM_DEV_TOKEN=change-me` enables development mode, where `host` and `join`
  accept `--dev-token change-me` without an account.
- Every user action is reachable from the command line: `coroom doctor`, `probe`, `login`,
  `whoami`, `logout`, `friends`, `invite`, `host`, `join`; `coroom-server backup`, `admin`,
  `migrate`. A test verifies each one.
- `deploy/`: `cp .env.sample .env && docker compose up -d`.

## Deployment rules
- No ACME and nothing that depends on internet: server and app work the same on a LAN, a VPN or
  exposed, without outbound internet. The operator provides the certificate.
- Driver-dependent features carry a declared fallback (architecture §3).

## Commits and versions
- Commit subjects in English, imperative, descriptive; one commit per finished item; no AI
  attribution.
- Strict Semantic Versioning, bumped by hand in the single version field of the workspace
  `Cargo.toml` (and the tag in the README's Windows install line, which `scripts/release.sh check`
  compares), in the pull request that needs it: incompatible change → major, new user-visible
  capability → minor, fix or performance → patch. In doubt, the bigger one.
- A docs- or CI-only change does not bump the version and publishes nothing.

## Licenses
Apache-2.0, except `apps/server` (AGPL-3.0-or-later).

## Repository privacy
The repository is public: never real emails or names, domains, IPs, exposed ports or server paths,
passwords, keys, tokens, certificates or connection strings, nor anyone's concrete hardware models
or the apps on their machine (families such as "RTX 50" or "Radeon" are fine for driver talk).
Use fictitious values (`coroom.example.com`, `admin@example.com`, `change-me`, the documentation
ranges `192.0.2.0/24`, `198.51.100.0/24`, `203.0.113.0/24`) kept in `deploy/.env.sample`; real
values only in the ignored `deploy/.env`. Images and binaries carry no metadata. The
`no_file_names_a_specific_gpu_or_cpu_model` test and the `commit-msg` hook guard this.

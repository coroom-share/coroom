# Tooling

What the scripts in `tools/` and the root configuration files do, and why they are set up as they
are. The build steps themselves are in [`CONTRIBUTING.md`](../../CONTRIBUTING.md).

## FFmpeg build

- `tools/ffmpeg.lock` pins the FFmpeg build for development and CI: a release of
  BtbN/FFmpeg-Builds, shared LGPL variant (no x264, x265 or anything GPL), with `hwcontext_vulkan`,
  libsvtav1, libdav1d, libvpl, AMF, NVENC/NVDEC and VAAPI.
- Format: `KEY=value`, one per line, read by both bash and PowerShell without executing it.
  `FFMPEG_VERSION`, `BTBN_TAG`, and for each platform the file name (`LINUX_FILE`,
  `WINDOWS_FILE`) and its SHA-256 (`LINUX_SHA256`, `WINDOWS_SHA256`).
- `tools/fetch-ffmpeg.sh` (Linux) and `tools/fetch-ffmpeg.ps1` (Windows, `-Force`, `-Dest DIR`)
  download the pinned file of the release, check its SHA-256 and extract it into
  `third_party/ffmpeg/`. A stamp file `.coroom-ffmpeg` (tag, file, SHA-256) skips the download when
  the build is already there. Afterwards they list the encoders and decoders of interest.
- Pinning a new release: `tools/fetch-ffmpeg.sh --pin` (latest autobuild) or
  `--pin autobuild-YYYY-MM-DD-HH-MM`, from Linux or WSL. It fills the tag, both file names and their
  SHA-256, taken from the release's `checksums.sha256` or, when the release has none, computed
  after downloading. `GITHUB_TOKEN`, if set, avoids the GitHub API rate limit.
- Never pin `latest`: that release is replaced every day and its SHA-256 changes.
- Prefer the last autobuild of a month that has already ended (`autobuild-YYYY-MM-<last day>-…`):
  the origin deletes the daily builds when the month changes and keeps that one for about two
  years. With a daily one, the download fails with 404 as soon as the CI cache expires.
- On Windows the DLLs stay in `third_party\ffmpeg\bin`: `coroom-codec` copies them next to the
  executables of `target\<profile>\` when building; for tests, that directory goes on `PATH` (CI
  does it). The Windows zip has a single root directory (`ffmpeg-…-win64-lgpl-shared-X.Y`).
- Another FFmpeg >= 8.0 build works by exporting `FFMPEG_INCLUDE_DIR` and `FFMPEG_LIBS_DIR`, which
  take priority over `.cargo/config.toml`.

## Meson packages

`tools/fetch-meson-wraps.sh [--force]` downloads into `third_party/meson-packagecache/` the meson
packages that `webrtc-audio-processing` (voice processing on Linux and Windows) needs: abseil-cpp 20240722.0
and its WrapDB patch, the same files and SHA-256 that the crate's `subprojects/abseil-cpp.wrap`
pins. Each entry is `name|SHA-256|URL`, the URL being the GitHub release copy of the WrapDB file.
With `MESON_PACKAGE_CACHE_DIR` pointing there, meson downloads nothing at build time
(wrapdb.mesonbuild.com may be unreachable from CI or behind a proxy).

## `.cargo/config.toml`

- `FFMPEG_INCLUDE_DIR`, `FFMPEG_LIBS_DIR`, `FFMPEG_LINK_MODE=dynamic`: read at build time by
  `rusty_ffmpeg` (the low-level binding under `rsmpeg`): headers for `bindgen` and the shared
  libraries to link. They point at the build pinned in `tools/ffmpeg.lock`.
- `MESON_PACKAGE_CACHE_DIR`: where meson takes abseil-cpp from (see above).

## Toolchain and lints

- `rust-toolchain.toml` pins the Rust version so CI, the server Dockerfile and development use
  the same one. Raise it when a new stable is out and `cargo clippy -D warnings` passes.
- `clippy.toml`: tests may use `unwrap()`; production code may not (workspace lint
  `clippy::unwrap_used`).

## Network emulation

`tools/netem.sh` applies or removes `tc netem` on an interface (default `lo`) to test media with
loss, jitter and a bottleneck. Linux only; needs root (`CAP_NET_ADMIN`) and `iproute2`.

| Command | Effect |
|---|---|
| `sudo tools/netem.sh apply` | 2 % loss and 10 ms ± 5 ms (the simulated loss of the tests) |
| `sudo tools/netem.sh profile NAME` | one profile of the network matrix |
| `sudo tools/netem.sh clear` | removes it |
| `tools/netem.sh status` / `profiles` | shows the current qdisc / lists the profiles |

Profiles (the same as `LossyConfig::profile`; the names are part of the interface and checked by
`crates/transport/tests/lossy.rs`):

| Profile | Shape |
|---|---|
| `lan` | no loss, 1 ms |
| `good` | 0.5 %, 15 ms ± 3 ms |
| `medium` | 2 %, 30 ms ± 10 ms |
| `bad` | 5 %, 60 ms ± 20 ms and 1 % reordering |
| `bottleneck` | 10 ms and the link limited to 8 Mbit/s: netem for the delay, `tbf` under it for the rate (200 ms of queue) |

`apply` reads `NETEM_DEV` (`lo`), `NETEM_LOSS` (`2%`), `NETEM_DELAY` (`10ms`) and `NETEM_JITTER`
(`5ms`). On `lo` every packet goes through the queue once, so each direction gets the loss and the
delay. The `netem_*` tests detect netem on `lo` and skip when it is absent:
`cargo test -p coroom-transport -- netem`; `cargo test -p coroom --test matrix -- netem_matrix
--nocapture` applies each profile itself.

## Decoder probe samples

`tools/probe-samples.sh` regenerates the 4:4:4 samples of the decoder probe
(`crates/codec/src/ffmpeg/samples/`): the probe pattern (ignored test `write_the_444_pattern`,
written to `COROOM_PATTERN_OUT`) encoded as HEVC Main 4:4:4 with x265 and as AV1 High (4:4:4) with
libaom, without B-frames, one frame per packet. Each sample is a list of frames, each prefixed by
its length (u32 little-endian). HEVC access units are split at their delimiter (NAL 35, `aud=1`);
AV1 temporal units at their temporal delimiter OBU (type 2). Needs an `ffmpeg` with libx265 and
libaom (the distribution's works).

## CI helpers

- `tools/timing-report.sh REPORT` turns the timing warnings of the tests (`COROOM_TIMING_REPORT`,
  one `file:line<TAB>test<TAB>message` line per threshold exceeded; see `crates/testkit`) into
  GitHub Actions annotations and a table in the job summary. It never fails: timing thresholds
  report, they do not block. Windows paths arrive with backslashes and are turned into repository
  paths; workflow-command data escapes `%`, and properties also escape `:` and `,` (unit test names
  contain `::`).
- `tools/prune-cargo-target.py PROFILE_DIR MESSAGES.json` deletes from a cargo profile directory
  (`target/release`, `target/<triple>/release`) what the last build did not use: old versions of
  dependencies and workspace crates, which cargo never deletes. This keeps the `target/` that CI
  caches between runs (Flatpak and server image) from growing with every commit.
  - `MESSAGES.json` is the output of `cargo build --message-format=json-render-diagnostics`: one
    `compiler-artifact` per unit, also for units already up to date, and one
    `build-script-executed` per build script. Everything carrying the hash of one of those units
    is kept; the rest of `deps/` and `build/` is deleted.
  - Executables are the exception: cargo reports them by their unhashed copy
    (`target/release/NAME`), so of `deps/NAME-<hash>` the newest is kept, the one of the last build
    that linked it. Only the extensionless executable counts: its `.d` has the same hash, and a
    library with the same name leaves another `NAME-<hash>.d` that does not.
  - `.fingerprint/` is not touched (small files; if a fingerprint points at a deleted artifact,
    cargo rebuilds it). With no artifacts in the messages (cargo failed or was called wrongly) it
    deletes nothing and exits 1.
- `tools/check-locks.sh` checks that `Cargo.lock`, `fuzz/Cargo.lock` and the Flatpak's
  `cargo-sources.json` match the manifests; the pre-push hooks run it.

## Test runner (`.config/nextest.toml`)

- `cargo nextest run --workspace` runs each test in its own process and the binaries in parallel.
- Group `realtime` (at most two at once): tests that move media in real time (full sessions,
  voice, 1 kHz input, the network matrix), so they share the CPU with the rest without starving.
  Under plain `cargo test` the same binaries take a shared lock and run one at a time.
- Group `transport-media` (one at a time): the media tests of `coroom-transport`; the 80 Mbit/s one
  takes socket buffer from the others even without a real network.
- Their timing thresholds warn without failing (`coroom_testkit::timing_assert!`); what the run
  checks is that they work.
- A hung test is cut after 5 minutes (`slow-timeout` 60 s × 5) instead of leaving CI waiting. The
  long ignored tests (`soak`, hours; the video QA, minutes) are not cut when asked for with
  `--run-ignored`.
- Profile `ci`: `fail-fast = false`, so CI shows every failure at once.

## Repository files

- `.gitattributes`: LF line endings in every checkout, Windows included: tests read source and
  catalogs as they are, and PowerShell and MSBuild accept LF.
- `.gitignore`: build output (`/target/`, Windows packages from `packaging/msix/build.ps1` in
  `/dist/`, flatpak-builder directories), local server data (self-signed certificate, database),
  deployment secrets, `third_party/` (FFmpeg and meson downloads), the Windows virtual gamepad
  driver's build output and test certificates, and fuzzing corpus, crashes and coverage (the seeds
  in `fuzz/seeds/` are tracked).
- `.dockerignore`: minimal context for `deploy/Dockerfile`. `rust-toolchain.toml` is included
  because the image builds with that Rust version, like CI. `artifacts`, `upload` and `digests` are
  the packages the release workflow downloads into the checkout.

## cargo-deny (`deny.toml`)

- Targets: only Coroom's platforms (Linux and Windows on x86_64 and aarch64, and the Android guest
  on aarch64 and x86_64), so Windows is covered from Linux and dependencies exclusive to other
  targets do not count (such as `ring` on wasm32 through quinn-proto).
- Advisories: vulnerabilities are always errors; unmaintained, unsound and yanked crates too.
- Ignored advisories, each to be removed when its condition goes away:
  - `RUSTSEC-2024-0436` `paste` (build-time proc-macro) is archived. It comes with `rsmpeg` 0.18,
    the chosen FFmpeg 8 binding (`ffmpeg-next` is in maintenance mode); no `rsmpeg` without it.
    Revisit when `rsmpeg` moves to `pastey`.
  - `RUSTSEC-2026-0192` `ttf-parser` is unmaintained since 2026; it comes with `fontdb` 0.23 via
    `cosmic-text` 0.15 (the text engine of `iced` 0.14), and with `ab_glyph` via the Adwaita
    decorations of `winit` 0.30 on Wayland. The newer ones (`fontdb` 0.24, `skrifa`) arrive with
    `iced` 0.15; the icon SVGs no longer use it (`resvg` 0.48 without text).
  - `RUSTSEC-2026-0370/0371/0372` `zvariant`, `zbus_names` and `zvariant_derive` are no longer
    published separately: since `zbus` 6.0.0 (2026-10-16) they are modules of `zbus`. They come with
    `zbus` 5, used by `ashpd` 0.13 (all portals), `keyring` 4 (through `secret-service`) and
    `coroom-audio`; neither `ashpd` nor `keyring` has a `zbus` 6 release yet. Not a vulnerability.
    Remove when moving to `zbus` 6 (and `coroom-audio` with them).
  - `RUSTSEC-2026-0387` `crypto-bigint` 0.5.5: operations meant to be constant-time (subtraction,
    division, Montgomery multiplication) may branch on the secret; fixed only in 0.7 (>= 0.7.6).
    It comes with `elliptic-curve` 0.13 via `p256`, `p384` and `k256` of `openmls_rust_crypto`
    0.6.0 and its `hpke-rs-rust-crypto` 0.7.0; that provider is the last one for `openmls` 0.9 and
    does not accept `hpke-rs-rust-crypto` 0.8, which moves to `elliptic-curve` 0.14. Coroom does no
    secret operations on those curves: the MLS suite is X25519 and Ed25519
    (`coroom_crypto::mls::CIPHERSUITE`; a `KeyPackage` or `Welcome` of another suite is rejected)
    and its HPKE (X25519 and X-Wing) uses the `hpke` crate. The most a remote peer reaches is the
    signature check of a `KeyPackage` of another suite, which handles only public data. Remove
    when `openmls_rust_crypto` ships with `elliptic-curve` 0.14.
  - `RUSTSEC-2026-0459` SQLite before 3.54.0 may return uninitialised process memory when opening
    a database next to a tampered `-wal` file with another page size (CVE-2026-119375, local
    vector). `libsqlite3-sys` 0.37.0 bundles SQLite 3.51.3 and comes with `sqlx-sqlite` 0.9.0 of the
    latest `sqlx`, which requires `libsqlite3-sys` < 0.38; the fix is in 0.39. The server only
    opens its own database (`coroom.db`, which it creates in the operator's data directory) with
    its own parameterised queries, never a database received over the network. Exploiting it needs
    write access to that directory, and restoring a backup deletes the `-wal`
    (`deploy/README.md`). Remove when `sqlx` accepts `libsqlite3-sys` 0.39.
- Licenses: `Apache-2.0 WITH LLVM-exception` is for `target-lexicon` (build dependency of
  `libspa-sys`); `OFL-1.1` is the fonts' (Inter embedded in `coroom-ui`). Neither is strong
  copyleft. The list is the project's policy, not the current inventory, so unused entries do not
  warn. `clipboard-win` and `error-code` (Windows clipboard, of `clip` and of
  `iced_winit` via `window_clipboard`) are BSL-1.0, permissive.
- `webrtc-audio-processing` declares its license with `license-file` (`COPYING`, WebRTC's
  BSD-3-Clause): cargo-deny recognises it by scanning the file (the `no-license-field` notice is
  informational). libopus (`opusic-sys`) is BSD-3-Clause.
- `[licenses.private] ignore = true`: workspace crates are not published (`publish = false`); their
  licenses (Apache-2.0, and AGPL-3.0-or-later for `coroom-server`) are not checked as dependencies.

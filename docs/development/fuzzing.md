# Fuzzing

The `cargo-fuzz` targets live in `fuzz/`; commands, CI and the input format table are in
[`fuzz/README.md`](../../fuzz/README.md). When to extend a target and which checks to run is in
[`CONTRIBUTING.md`](../../CONTRIBUTING.md) ("Before a pull request", *Network input*). Findings
the targets cover are in [`security-findings.md`](security-findings.md).

## Workspace (`fuzz/Cargo.toml`)

- Its own workspace (`[workspace] members = ["."]`), excluded from the root one: `cargo fuzz`
  needs nightly and its own flags. Its `Cargo.lock` is separate and CI builds it with `--locked`.
- `coroom-codec` and `coroom-audio` are built without default features: no FFmpeg and no platform
  backends, only the parsing logic (`coroom-audio` keeps `bundled-opus`).
- `coroom-server` is built with the `fuzzing` feature, which exposes the `coroom_server::fuzzing`
  harness (`Harness`, `METHODS`).
- The `[profile.dev]` and per-package `opt-level` entries copy the root workspace's development
  profile, so `cargo check --target-dir target` here reuses what the root already compiled.
- `[profile.release] debug = "line-tables-only"`: `cargo fuzz` builds in release with debug
  assertions; this keeps crash backtraces readable.

## Shared reader (`fuzz/src/lib.rs`)

The input formats of every target are in `fuzz/README.md`; the seeds in `fuzz/seeds/<target>/`
are written by the `fuzz_seeds` test of `crates/session` (ignored; run by hand) and checked by
`committed_seeds_match_the_generator`, which regenerates them in a temporary folder and compares
names and bytes. Every seed is deterministic except `crypto_mls`, whose keys and secrets come from
the system RNG (the crypto crate takes no seeded RNG); signalling seeds carry fixed bytes in place of
MLS messages, which the server and `proto::signal` treat as opaque. `.gitattributes` marks the seeds
binary, so no checkout rewrites their line endings.

| Item | Behaviour |
|---|---|
| `Bytes<'a>` | Reader over the fuzzer bytes; once they run out, every read returns zeros or an empty slice |
| `Bytes::new(data)` | Reader over `data` |
| `Bytes::is_empty` | `true` when nothing is left |
| `Bytes::u8` | One byte |
| `Bytes::u16`, `Bytes::u32` | Big-endian integers |
| `Bytes::take(len)` | Up to `len` bytes |
| `Bytes::chunk` | A slice preceded by its length (`u16` big-endian) |
| `Bytes::rest` | Everything left |
| `chunks(parts)` | Encodes parts with their length in front, the `Bytes::chunk` format; parts longer than `u16::MAX` are truncated |

## Targets

Every target must never panic on any input; the properties below are asserted on top of that.

### Protocol (`coroom-proto`)

- `proto_media`: media object header v2 (`proto::media`). `ObjectHeader::parse` and
  `parse_datagram` on arbitrary bytes; an accepted header serializes back identically except for
  the reserved byte (index 3), which is ignored when reading and written as 0. A datagram's payload
  length equals `payload_len` and is at most `ObjectHeader::MAX_PAYLOAD`.
- `proto_audio`: audio packet header (`proto::audio`); exact round trip and `is_audio_datagram`.
- `proto_input`: guest input format (`proto::input`). The first byte selects the mode:
  `InputPacket` (with its state), `InputMessage` (postcard), datagram and stream preamble, or
  `StreamFrames`. For a packet, applying the diff from any state leads to the packet's state
  (checked when the state carries an absolute pointer position). The stream arrives in arbitrary
  chunks; what is pending never exceeds what was received.
- `proto_hid`: HID report descriptors (`proto::hid`). What `parse` accepts respects the limits the
  host uses to recreate the gamepad: each report fits in `MAX_REPORT_BYTES` plus the byte of its
  report id, and without report ids there is at most one feature report.
- `proto_control`: control messages (`proto::control`) framed by length (`proto::codec::FrameBuffer`).
  Arbitrary stream chunks use no more memory than one message bound, and every accepted message
  encodes and decodes back to itself.
- `proto_chat`: what a room member can make another one decode besides control messages: the
  frames that open an image transfer (`proto::blob`) and the chat entries and history that travel
  sealed inside `Chat` and `ChatHistory`. Every accepted frame fits in `BLOB_FRAME_MAX` and
  round-trips; every entry within its limits fits in `CHAT_ENTRY_MAX_BYTES`, with or without an
  image, and a history within its limits fits in `CHAT_HISTORY_SEALED_MAX`.
- `proto_signal`: signaling messages (`proto::signal`) with the server maximum
  (`coroom_server::signal::MAX_SIGNAL_MESSAGE`); exact round trip.
- `proto_relay`: relay frames (`proto::relay`). Nothing that is not a relay frame is ever taken for
  one (it goes to QUIC: a relay frame never has the QUIC fixed bit), and every accepted frame
  encodes and decodes back to itself.
- `proto_api`: API JSON bodies (`proto::api`). The first byte selects the type; whatever is
  accepted serializes again in a stable way. The last selector tests the hexadecimal encoding of
  keys and signatures.
- `proto_update`: the update feed (`proto::update`). An own version (`Bytes::chunk`) and a
  `latest.json` body; an accepted release is newer than the own version, its page is under
  `RELEASES_PAGE` and every package links under `DOWNLOADS`. A parsed
  `Version` reads back from its text. Seeds are written in the exact output format of
  `scripts/latest-json.sh`; a Unix test of `crates/session` compares one with the script's output.

### Transport (`coroom-transport`)

- `transport_media`: media reassembly with FEC and NACK (`transport::media::ReceiverCore`) from
  arbitrary datagrams and an advancing clock. Memory stays bounded by `MAX_OPEN_GROUPS` and
  `MAX_PENDING_OBJECTS` (finding M-1 in `security-findings.md`). Input is a series of commands:
  `op % 4 == 0` advances the clock `u8` ms and fires deadlines (`poll`, with an RTT from 4 to
  256 ms); `op == 0xFF` sets the video interval to a `u16` × 10 µs (like `CodecSelected`, which the
  receiver clamps); otherwise the next datagram (`u16` length + bytes) is delivered.
- `transport_loopback`: local loopback reassembly (`transport::loopback::Reassembler`) with
  arbitrary datagrams (`u16` length + bytes each); frames in flight stay bounded.

### Cryptography (`coroom-crypto`)

- `crypto_sframe`: SFrame decryption (`crypto::sframe`) of arbitrary bytes with installed keys
  (two epochs, three senders). Mode `0`: arbitrary packets (`u16` length + bytes) through the same
  decryptor; none authenticates (unless the fuzzer reproduces a valid seed). Mode `1`: the rest is
  encrypted as sender `rest[0] % 3` and decrypts back the same; repeating it is `Replay`; changing
  any byte invalidates it.
- `crypto_input`: input encryption (`crypto::input::InputCipher`) with a fixed pairwise secret.
  Mode `0`: arbitrary sealed messages (`u16` length + bytes) opened by the host; none
  authenticates and the anti-replay window does not panic on arbitrary sequences. Mode `1`: the
  guest seals the rest with sequence numbers the fuzzer skips ahead, the host opens it unchanged,
  and opening it again is a replay.
- `crypto_mls`: `RoomGroup::process` (`crypto::mls`) with arbitrary messages in a host and guest
  group. Corrupt messages return an error without changing the epoch. The first byte selects the
  mode: process in the guest, process in the host, join with an arbitrary `Welcome` or add an
  arbitrary `KeyPackage`. The group is kept across runs in a static; a group that grew past
  8 members or that a member left is rebuilt so the state stays bounded.

### Server (`coroom-server`, through the `fuzzing` harness)

- `server_api`: HTTP routes (`routes::dispatch`) with arbitrary JSON bodies, paths and queries,
  with and without the administrator session, on a temporary SQLite. Never a 5xx: bad input is a
  4xx. Input: method (`u8`), session (`u8`: 0 none, 1 administrator, 2 fake token), path up to
  the first `0x00` (if it does not start with `/`, `/api/v1/` is prepended) and the body.
- `server_signal`: `signal::Hub::run`. A session receives arbitrary bytes (with a valid
  development `Auth` first if the first byte is odd) and closes; the session ends and no rooms are
  left open.
- `server_relay`: `relay::Relay` as the socket hook. Arbitrary frames from four source addresses,
  interleaved with valid bindings of a room's host and guest, never bind more peers than the room
  has (two), and anything with the QUIC fixed bit is left to QUIC.
- `server_avatar`: uploaded avatar validation (`avatar::validate`) with arbitrary bytes. Never more
  memory than its limits allow (headers that claim 60 000 pixels, chunks that decompress too
  much). What it accepts is a square PNG of the allowed size (`AVATAR_SIDE_MIN..=AVATAR_SIDE_MAX`),
  and validating it again gives the same bytes and the same version. Input: the whole file.

### Media (`coroom-codec`, `coroom-audio`)

- `codec_slices`: slice splitting of an encoder packet (`codec::slices::split_slices`) with
  arbitrary bytes: H.264 and HEVC (Annex B) and AV1 (OBU). The ranges cover the packet in order
  and without gaps.
- `codec_picture`: chat pictures (`codec::picture`) with arbitrary files. What `decode` or `Player`
  opens is a file `probe` accepts and never has more pixels than it says (up to 8 frames per run).
  What `prepare` accepts is a file that `probe`, `decode` and, for an animation, `Player` open with the
  size it reports, with a preview of at most 16 pixels a side. `prepare` runs only on files of up to
  16 KiB that claim at most 256 pixels a side: it trusts the user's own files with much more. The same
  bytes also make a `Preview` for `preview_rgba`. Input: the whole file.
- `audio_jitter`: audio jitter buffer (`audio::jitter::JitterBuffer`) with arbitrary packet
  sequences (reordering, duplicates, gaps and wraparound of the 32-bit sequence) and an advancing
  clock. Input: commands. Byte `op`: if `op % 3 == 0`, `pop` after advancing `u8` ms (an even `op`
  also sets the extra delay); otherwise `push` with sequence `u32`, capture `u32`, flags `u8`,
  advance `u8` ms and the packet (`u16` + bytes).

## Seeds (`crates/session/tests/fuzz_seeds/`)

The ignored test `fuzz_seeds` rewrites `fuzz/seeds/` from the real types: authentic SFrame
packets, MLS commit/Welcome/KeyPackage, sealed input, FEC datagrams, signaling and relay sessions,
API requests, PNG avatars (`png.rs` builds uncompressed PNGs, including one whose header claims
60 000 × 60 000) and chat pictures (`picture.rs`: PNG, JPEG as `prepare` writes it, JPEG in several
scans, progressive JPEG and one with a frame hidden behind another, WebP, and GIFs with literal LZW
codes, every disposal, interlacing and a cut end; none carries metadata, which `metadata` and
`orientation` in the tests of `coroom-codec` cover). None of them depends on a deflate compressor,
whose output changes with the features of a build. The seed file names are part of the committed
data: rename a seed in the generator and in `fuzz/seeds/` together, so a regeneration replaces the
committed files instead of adding new ones.

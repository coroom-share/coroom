# coroom fuzzing

[`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) (libFuzzer) targets for everything that
reads data from the network (see `docs/development/security-findings.md`). It is a separate
workspace, excluded from the root one, because `cargo fuzz` needs nightly and its own flags; on
stable only the build is checked. Design notes per target: `docs/development/fuzzing.md`.

```bash
cargo check --manifest-path fuzz/Cargo.toml --target-dir target --bins

rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked
cargo +nightly fuzz run --target-dir target/fuzz proto_media \
  fuzz/corpus/proto_media fuzz/seeds/proto_media -- -max_total_time=60

cargo test -p coroom-session --test fuzz_seeds -- --ignored
```

The first command checks that the targets build (stable, reusing the root workspace's `target/`).
The next three run one target on nightly: the growing corpus goes to `fuzz/corpus`, the seeds are
never modified. The last one regenerates the seeds from the tests; commit what it changes. The
`committed_seeds_match_the_generator` test of the same file fails while a committed seed differs
from what the generator writes. Only `crypto_mls` is random (MLS keys and group secrets come from
the system RNG on every run): its names are checked, not its bytes.

A crash leaves its input in `fuzz/artifacts/<target>/`; reproduce it with
`cargo +nightly fuzz run --target-dir target/fuzz <target> fuzz/artifacts/<target>/<file>`
and fix it with a regression test in the affected crate. CI (`.github/workflows/fuzz.yml`) runs
each target for 120 s with AddressSanitizer every week and on demand.

## Targets and their input format

`Bytes::chunk` (in `src/lib.rs`) is a slice preceded by its length (`u16` big-endian).

| Target | What it tests | Input |
|---|---|---|
| `proto_media` | `ObjectHeader::parse` and `parse_datagram`; round trip | The datagram |
| `proto_audio` | `AudioHeader::parse` and `split_redundant`: no panics, exact round trip | A packet, a packet with copies |
| `proto_input` | `InputPacket`, `InputMessage`, datagrams, preamble and `StreamFrames` | Mode byte (`% 4`) and the rest (chunks in mode 3) |
| `proto_hid` | HID report descriptors (`hid::parse`): report size limits | The whole descriptor |
| `proto_control` | `FrameBuffer` + `ControlMessage`; round trip | Stream chunks |
| `proto_chat` | What travels sealed or outside the control stream: `BlobRequest` and `BlobReply` frames, a `ChatEntry` and a chat history; round trip and size bounds | Mode byte (`% 4`) and the frame or the body |
| `proto_signal` | `FrameBuffer::with_max(MAX_SIGNAL_MESSAGE)` + `SignalMessage` | Stream chunks |
| `proto_relay` | `relay::Frame::parse`, `data_peer` and `set_data_peer`; round trip; nothing with the QUIC fixed bit belongs to the relay | The frame |
| `proto_update` | `update::newer_than` on `latest.json` and `Version` round trip; only newer versions and links from the project's releases | Own version (`Bytes::chunk`), then the body |
| `proto_api` | API JSON types (23 types) and hexadecimal | Type byte and the body |
| `transport_media` | `ReceiverCore`: FEC, `Nack`, deadlines; bounded memory | Commands: `op % 4 == 0` advances `u8` ms and fires deadlines; `0xFF` sets the video interval (`u16` × 10 µs); otherwise a datagram (chunk) |
| `transport_loopback` | Local loopback `Reassembler` | Datagrams (chunks) |
| `crypto_sframe` | `FrameDecryptor` with two epochs and three senders installed | Mode 0: packets (chunks); mode 1: leaf, track, position to flip and plaintext |
| `crypto_input` | `InputCipher::open` and the anti-replay window | Mode 0: sealed messages (chunks); mode 1: channel, sequence skip and plaintext (chunk) per message |
| `crypto_mls` | `RoomGroup::process`, `join` and `add_member` | Mode byte (`% 4`) and the message |
| `server_api` | Server `routes::dispatch` with a temporary SQLite (harness `coroom_server::fuzzing`) | Method, session (0 none, 1 administrator, 2 fake), path up to `0x00`, body |
| `server_signal` | `Hub::run`: a whole signaling session | Byte (odd: development `Auth` first) and the stream bytes |
| `server_relay` | `Relay` as the socket hook: bindings, forwarding, limits; at most the two room peers bound | Commands: byte with the source (`>> 4`, of 4) and the command (`% 4`): 0 and 1 bind the host or the guest with a valid `Bind`; otherwise a frame (chunk) |
| `server_avatar` | Server `avatar::validate`: decoding limits, own PNG stable on revalidation | The uploaded file |
| `codec_slices` | `split_slices` for H.264, HEVC and AV1 | Codec byte and the packet |
| `codec_picture` | Chat pictures: `probe`, `decode` and `Player` within their limits; what `prepare` accepts opens again with the same size; `preview_rgba` | The file |
| `audio_jitter` | `JitterBuffer` with arbitrary sequences | Commands: `op % 3 == 0` advances and pops; otherwise pushes a packet (sequence, capture, flags, advance and chunk) |

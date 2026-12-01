# coroom-session: Tests, tests::fuzz_seeds

## Tests

- `crates/session/tests/loopback.rs`, `tests/loopback_dmabuf.rs` (public API): capture options,
  32-bit id wrap, small OpenH264 pipeline (every stage, CPU copies per stage: capture 0, encode 1,
  decode 1, null present 0), GPU input mapping, `capture_frames_for`, configuration errors, DMA-BUF
  move without copy.
- `src/loopback/tests/*` (crate-private): lost source, live capture options, stream size, channel
  policies, bitrate gate, decoder fallback/renegotiation/keyframe waiting, encoder reopen bounds,
  GPU import fallback, still-screen repetition (CPU and DMA-BUF).

## tests::fuzz_seeds

Integration test binary `fuzz_seeds` (`tests/fuzz_seeds/main.rs`), ignored by default:
`cargo test -p coroom-session --test fuzz_seeds -- --ignored`. Regenerates `fuzz/seeds/<target>/`
(deleting the directory first) from the same types and vectors the tests use: valid messages of each
format, one-frame datagrams with FEC, SFrame packets and input seals that are **authentic** under the
targets' fixed keys, real MLS messages and API requests. Input formats per target are in
`fuzz/README.md`; if one changes, change the seed here and regenerate. At least 50 seeds are written.

- `common`: `chunks` (each part prefixed by its `u16` BE length, the format of
  `coroom_fuzz::Bytes::chunk`), `prefixed`, `frame` (codec encode), `json`, `Seeds` writer,
  `PAD_DESCRIPTOR` (HID descriptor of a simple gamepad: 8 buttons and two axes, report id 1).
- `media`: `frame_datagrams` builds one frame's datagrams like `MediaSender::send_frame` (64-byte
  source symbols with a `u32` BE length prefix, then repair objects); seeds for `proto_media`,
  `transport_media`, `transport_loopback`, `proto_audio`, `audio_jitter`.
- `input`: `proto_input`, `proto_hid`, `crypto_input` (pairwise secret `[0x42; 32]`, guest role).
- `crypto`: `crypto_sframe` (the ring of `fuzz_targets/crypto_sframe.rs`, same fixed keys: epochs 1
  and 2, leaves 0..3, key byte `epoch*16+leaf`) and `crypto_mls` (fresh identities: these seeds and
  the signalling ones that embed the KeyPackage/commit change on every run).
- `control`: `proto_control`.
- `signal`: `proto_signal`, `server_signal` (in `server_signal` the dev Auth is added by the harness
  when the first byte is odd), `proto_relay`, `server_relay` (host from source 0 and guest from 1,
  bound; data both ways, a refresh and a QUIC packet).
- `api`: `proto_api`, `server_api`.
- `png`: `crc32` (PNG chunk CRC, polynomial `0xEDB88320`), `gray_png(header, data)` (uncompressed
  8-bit gray PNG in one deflate stored block, up to 65 535 bytes, no dependencies; the header may
  declare a different size than the data), `server_avatar` seeds (including a 60 000 × 60 000 header
  with 16 × 16 data, rejected without allocating) and `codec_slices` (H.264, HEVC, AV1).

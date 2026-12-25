# coroom-proto: tests

## tests (layout)

Integration tests in `crates/proto/tests/`: `alpn.rs`, `api.rs`, `hex.rs`, `video.rs`,
`blob.rs`, `control/main.rs` (+ `chat.rs`, `datagram.rs`, `strategy.rs`, `strategy/media.rs`,
`strategy/room.rs`), `signal/main.rs` (+ `strategy.rs`). The proptest message strategies are split
into weighted groups (`prop_oneof![n => group()]`, weights = number of variants per group) so each
variant keeps its original probability.

# coroom-crypto: tests/gates, tests

## tests/gates (integration test)

E2EE cost gates (`docs/development/architecture.md` §2.3) and input encryption gate. Each measures with `Instant` the median of
200 iterations after 20 warm-up runs and warns (`timing_assert!`: machine dependent, does not fail CI) if above the
threshold; failing to round-trip does fail. Only meaningful optimised, hence `#[ignore]`; run with
`cargo test --release -p coroom-crypto -- --ignored --nocapture` (CI on Linux). Gates run one at a time through a
global mutex even when `cargo test` runs tests in parallel (otherwise they compete for cores and measure noise).
Equivalent `criterion` benches live in `benches/e2ee.rs`.

| Gate | Threshold |
|---|---|
| SFrame 128 KB encrypt + decrypt | 150 µs |
| MLS commit (with Welcome) in an 8-member group; processing it in a member (group restored to 8 untimed) | 20 ms each |
| HPKE seal + open, X25519 and (with `pq`) X-Wing | 1 ms |
| Input 64 B seal + open, median of batches of 100 (one op is below useful clock resolution) | 5 µs |

## tests

- `tests/mls/main.rs` (+ `membership.rs`, `errors.rs`): room of host + n guests; shared epoch and
  exporter; removal; foreign commit; application messages; corrupt input; duplicates/self-removal/
  guest commits; welcome needs matching bundle.
- `tests/sframe.rs`: two overlapping epochs, tampering, replay window, rotation, epoch/leaf checks,
  shared counter, buffer reuse. `src/sframe/tests.rs`: RFC 9605 Appendix A vector (needs private `seal`).
- `tests/hpke.rs`: seal/open, wrong identity/context, pairwise secret, signed X-Wing key.
  `src/hpke/tests.rs`: Ed25519 → X25519 conversion consistency (needs private `x25519_private`).

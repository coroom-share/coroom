# coroom-crypto: benches

## benches (`benches/e2ee.rs`)

E2EE benches (`docs/development/architecture.md` §2.3), run with `cargo bench -p coroom-crypto`; thresholded gates
are in `tests/gates.rs`.
- `sframe/encrypt+decrypt 17KB|128KB`: `encrypt_into` + `decrypt_into` with reused buffers.
- `hpke/seal+open X25519|X-Wing` (X-Wing with `pq`): 64 B plaintext.
- `mls/commit 8 members`: only the add commit (with its Welcome) in an 8-member group is timed;
  the removal returning the group to 8 members and `KeyPackage` generation are excluded.
- `mls/process commit on a member`: separate group (the previous one advanced epochs without its
  member processing the commits); times one member's `process` of the add commit.
- `input/seal+open 64B`: `InputCipher` datagram seal + open.

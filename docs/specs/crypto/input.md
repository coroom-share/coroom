# coroom-crypto: input, input::error, input::cipher, input::window

## input

Encryption of the guest's input with the pairwise key. Input does not use SFrame (every guest holds the MLS group
key): it is sealed with the HPKE `PairwiseSecret` the guest and host set up on joining, so **no other guest nor the
relay can read or forge it**.

- **Directional keys**: `HKDF-SHA256(salt = "coroom input v1", ikm = secret)` expanded with
  `"coroom input v1 guest→host"` and `"coroom input v1 host→guest"` (32 bytes each, AES-256-GCM from `aws-lc-rs`).
  Each end seals with its direction's key and opens with the other (`InputCipher::from_pairwise` with its `Role`).
- **`key_id`**: 32 bits expanded with `"coroom input v1 key id"`; equal on both ends, used to find the key (and the
  guest) of a datagram arriving through the relay.
- **Seal**: `channel (1 B) ‖ sequence (u64 BE) ‖ ciphertext ‖ tag (16 B)`. The 9 clear bytes are the AAD.
  Nonce (96 bits) = `direction (1 B) ‖ channel (1 B) ‖ 0 0 ‖ sequence (8 B)`; direction 0 = guest→host,
  1 = host→guest. Unique as long as each channel's sequence grows, which `InputCipher::seal` enforces.
- **Anti-replay**: window of `REPLAY_WINDOW` sequences per channel (stream and datagrams do not share numbering: a
  stream delay does not make datagrams stale).

| Item | Description |
|---|---|
| `REPLAY_WINDOW` (256), `HEADER_LEN` (9), `TAG_LEN` (16), `OVERHEAD` (25) | Window size; clear header; tag; bytes added per seal. |
| `SALT`, `GUEST_TO_HOST`, `HOST_TO_GUEST`, `KEY_ID` (crate) | HKDF labels above. |
| `Role` | `Host` (opens the guest's input), `Guest` (seals towards the host). |
| `Channel` | `Stream = 0` (reliable, state changes), `Datagram = 1` (continuous motion). Unknown byte → `Malformed`. |

## input::error

`InputCryptoError`: `Malformed` (too short or unknown channel), `OpenFailed` (other key, other direction or tampered
data), `Replayed(seq)`, `TooOld(seq)` (older than the window), `SequenceReused { seq, next }` (sealing with a
non-growing sequence would reuse the nonce), `Crypto(String)` (internal failure).

## input::cipher

- `Opened<'a> { channel, seq, plaintext }`: authenticated message.
- `InputCipher`: sealing/opening for one host↔guest pair. `Debug` shows `key_id` and `next_seal` only.
  - `from_pairwise(secret, role)`.
  - `key_id()`: public key identifier (same on both ends).
  - `next_seq(channel)`: next sequence `seal` accepts.
  - `seal(channel, seq, plaintext, out)`: appends the seal to `out` (after any existing prefix). `seq` must be
    ≥ `next_seq` and < `u64::MAX`, else `SequenceReused`.
  - `open(data, out)`: clears `out`, opens the other end's seal into it, checks then records the sequence in its
    channel's replay window (only after authentication).

## input::window

`ReplayWindow` (private): highest sequence seen and a 256-bit bitmap where bit `i` means `highest − i` was seen.
`check(seq)`: newer than highest → ok; age ≥ 256 → `TooOld`; bit set → `Replayed`. `mark(seq)`: first sequence
initialises; newer shifts the bitmap towards older by the difference (clears it if ≥ 256) and sets bit 0; older within
the window sets its bit.

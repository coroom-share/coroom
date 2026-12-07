# Security review: cryptography

Part of the security review of Coroom; the entry point, summary and threat model are in
[`security.md`](security.md). This file holds §2.1–§2.6 of the review by layer. The rest of §2 is
in [`security-review-server.md`](security-review-server.md) (§2.7–§2.9, §2.14) and
[`security-review-code.md`](security-review-code.md) (§2.10–§2.13).

## 2. Review by layer

### 2.1 Identity and secret storage

- Ed25519 pair generated with the system generator (`getrandom`); the seed lives in `Zeroizing` and
  in `SigningKey` (which wipes it when dropped). The `Debug` of `Identity`, `PqSigningKey`,
  `SealKey`, `InputCipher`, `MediaKeyRing` and `KeyPackageBundle` does not show secrets.
- System keyring (`keyring`, Secret Service / Credential Manager) by default; `FileStore` writes
  through a temporary file created with `0600`, `fsync` and rename (there is never a readable or
  half-written secret). In Flatpak, `SealedFile`: AES-256-GCM with an HKDF key from the secret of
  the `Secret` portal, a random 96-bit nonce per write (safe up to ~2³² writes per key) and the
  logical path as AAD, so one file cannot be passed off as another.
- Session tokens: 32 random, opaque bytes; the server stores only their SHA-256, one per device, 30
  days (12 h for those of the administration web). Passwords with Argon2id (OWASP).
- Observation without change: `FileStore` does not check the permissions of an identity file that
  already existed (if someone made it readable by hand). It always creates it with `0600`.

### 2.2 Key and nonce derivation

All domain labels are registered in `crates/crypto/src/domains.rs`, which takes them from the
constants each module uses. The tests check that **none is repeated**, that those derived from the
same secret are not prefixes of one another and that **every `"coroom…"` literal in the crate's
code is registered** (`every_label_is_unique`, `labels_of_the_same_secret_are_prefix_free`,
`every_coroom_literal_in_the_sources_is_registered`).

| Label | Use | Secret |
|---|---|---|
| `coroom sframe v1` | MLS exporter, context `leaf ‖ epoch` | MLS group |
| `SFrame 1.0 Secret key/salt ‖ KID ‖ suite` | HKDF-SHA512 of RFC 9605 | Base key of each sender |
| `coroom hpke v1\0` | Prefix of the HPKE `info` for sealing | — |
| `coroom pairwise v1\0`, `coroom pairwise secret` | `info` and exporter context of the pairwise secret (with both identities and the room) | HPKE |
| `coroom input v1` (salt), `… guest→host`, `… host→guest`, `… key id` | Directional input keys | Pairwise secret |
| `coroom xwing v1` (salt) | X-Wing seed from the Ed25519 seed | Ed25519 seed |
| `coroom ml-dsa-65 v1` (salt, `pq-sign`) | ML-DSA seed from the Ed25519 seed | Ed25519 seed |
| `coroom` / `coroom/portal-secret/seal/v1` | Salt and `info` of the Flatpak sealing key | Portal secret |
| `coroom safety number v1` | Prefix of the safety number's SHA-512 | — |
| `coroom chat v1` | MLS exporter, context `epoch (u64 BE)`, 32 bytes: AES-256-GCM chat key | MLS group |

**Nonces**, by construction and with a test:

- SFrame: `sframe_salt XOR CTR` with a counter per sender and epoch **shared** by all the ring's
  encryptors (`encryptors_of_the_same_sender_never_reuse_a_counter`) and a KID per sender and
  epoch; the ring rejects an epoch whose low 16 bits collide with the previous one
  (`epochs_must_increase_and_leaves_must_fit`). Two epochs with the same KID (65,536 apart) have
  different base keys (the exporter carries the epoch in the context). The ring sends only as its
  own leaf, set once when creating or joining the group (`the_own_leaf_is_set_once`); before that
  it sends nothing, so no member can seal with another's key and counters
  (`an_encryptor_made_before_the_own_leaf_is_known_never_sends_as_another_member`).
- Input: `direction ‖ channel ‖ sequence`, with a different key per direction; `InputCipher::seal`
  rejects a sequence that does not increase (`SequenceReused`).
- Chat: `leaf (u32 BE) ‖ counter (u64 BE)` with a counter per epoch in `ChatRing::seal`, which goes
  back to 0 with the new key (each epoch has its own); the associated data carries
  `epoch (u64 BE) ‖ kind` (message, history or clear), so a seal is not valid in another epoch or as
  another kind (`nonces_are_unique_per_sender_and_counter`,
  `sealed_messages_open_with_the_same_kind_leaf_counter_and_epoch`).
- HPKE: a new `enc` on every seal (base mode, a single message).
- MLS: those of `openmls`.

### 2.3 Epoch rotation: who stops reading when

Only the host makes commits; a commit from another leaf is rejected (`UnauthorizedCommit`). When a
guest enters, the host adds its `KeyPackage` (with the rule credential = signing key) and broadcasts
the commit; the newcomer receives the `Welcome` of the new epoch and **cannot read anything
earlier**. When someone is kicked, the removal commit rotates the epoch: the kicked guest cannot
derive the new exporter (`removed_guest_cannot_derive_the_new_exporter`) and the host encrypts from
that moment with the new epoch (`d_kicked_guest_stops_presenting_and_cannot_decrypt`, end to end).
The SFrame ring keeps the last two epochs so the rotation does not cut the stream: what was already
in flight encrypted with the previous one is still decrypted, nothing new is encrypted with it.

The chat follows the same epoch with its own ring (`ChatRing`, 4 epochs at most): when someone
**enters** the previous ones are kept, because all their members are still inside, and what was in
flight is opened; when someone **leaves** or is kicked all of them are forgotten, because whoever
left knows them. The host always seals with the newest. From the removal commit on, the kicked guest
receives nothing more and, even if it did (for example, through the relay), it could not open it
(`a_removed_member_cannot_read_what_is_written_after` in `crypto` and
`c_a_kicked_guest_cannot_read_what_comes_after` end to end). What it wrote before stays in the
history. The guest keeps up to 64 messages of an epoch it has not yet processed (the host may seal
with it before the commit arrives) and opens them when it installs it. A message a guest sealed with
an epoch the host has just forgotten (it was written while someone was leaving) is discarded: the
host says so in a `ChatRejected` and the guest, not receiving the echo, gets its slot of the limit
back after 20 s.

### 2.4 Anti-replay windows

- SFrame: 128 counters per KID (`REPLAY_WINDOW`); the counter is only recorded once the packet has
  been authenticated (a tampered packet does not consume its own); the table is cleaned of the KIDs
  of retired epochs, and an unknown KID is rejected before looking at the window, so its size is
  bounded by the installed senders (`replays_are_rejected`).
- Input: 256 sequences per channel (stream and datagrams separately) with a bitmap
  (`crypto::input`, window tests).
- Chat: per epoch and leaf, only counters greater than the last one opened (the control stream is
  reliable and ordered); the counter is recorded after authenticating; forgotten epochs take their
  table with them (`replays_and_unknown_epochs_are_rejected`).
- Device challenges: single use, 60 s, at most 4,096 pending.

### 2.5 Identity binding in TLS and safety number

Between peers, QUIC uses **raw public keys** (RFC 7250) that are the Ed25519 identity, and each end
demands the key that signalling announced. The server is pinned by its certificate fingerprint
(self-signed, `ServerTrust::Fingerprint`, with "Trust" the first time) or validated with the system
roots (operator certificate issued by an authority). The safety number (60 digits, SHA-512 of the
two sorted keys) is shown in the overlay, in the room and in Settings → Account and server, and is
remembered per peer.

**I-1 (no complete fix)**: the server is also the key directory (it sends the host's key in
`Joined` and the guest's in `PeerJoined`). A malicious server can, on first contact, present a key
of its own and act as a man in the middle; the signatures of MLS and of the HPKE offer do not
prevent it because it would sign with that key. **Comparing the safety number**, which the
interface asks for in the room, detects it. There is no automatic warning of an account's key change
because an account has several devices, each with its own identity. This is a current limitation; a
complete fix would be a list of each account's devices signed by an already verified device
(*cross-signing*) and a warning when an unsigned one appears.

### 2.6 Challenge signing and signature domains

The Ed25519 identity signs five kinds of message: the device challenge, the published X-Wing key,
the pairwise offer, MLS messages (`SignWithLabel`) and the TLS 1.3 `CertificateVerify`; with
`pq-sign`, also the hybrid signature and the binding of the ML-DSA key.
`domains::SIGNATURE_DOMAINS` describes them by their first byte and their length, and the tests
check that **no message can belong to two domains** (`signature_domains_are_pairwise_disjoint`) and
that real messages fall in their own (`real_signed_messages_fall_in_exactly_one_domain`, and
`the_device_challenge_is_its_own_signature_domain` in `coroom-transport` with `challenge_message`).

**C-2**: the device challenge is `host ‖ 32 bytes from the server`, without a label of its own. A
malicious server chooses the 32 bytes, but the message starts with a host name character and is at
most 287 bytes long: it cannot match a signed X-Wing key (1,268 bytes), an offer (starts with `0x00`
or, with X-Wing, `0x64` and is longer than 1,200), an MLS message (`0x10`-`0x1f`) or TLS (`0x20`).
The client also checks that the challenge's host is the URL's and that the challenge is 32 bytes
long. It is not changed because that would break the current protocol without need; with a
protocol change, the challenge would become
`"coroom device challenge v1\0" ‖ len(host) ‖ host ‖ challenge`.

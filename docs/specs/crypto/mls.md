# coroom-crypto: mls, mls::error, mls::signer, mls::key_package, mls::room, mls::room_state

## mls

Room MLS group (RFC 9420, `openmls`). The server is the delivery service: it forwards `commit` and
`welcome` without being able to read them.

Design:
- Mandatory suite `MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519`, provider `openmls_rust_crypto`
  with in-memory storage (group persistence comes with accounts). Each `RoomGroup` and each
  `KeyPackageBundle` owns its own provider.
- Basic credential containing the Ed25519 public key of the `Identity`; the MLS signing key **is**
  the identity key: `RoomGroup` signs with the identity `SigningKey` through `openmls_traits`'
  `Signer` trait (instead of copying private key bytes into an `openmls_basic_credential`
  `SignatureKeyPair`), so the identity fingerprint is the member's. Any `KeyPackage` whose credential
  does not match its signature key is rejected.
- Only the host (group creator) commits: guests reject commits from other members
  (`MlsError::UnauthorizedCommit`). Hence no concurrent commits, and the host merges its own commit
  as soon as it creates it.
- Commits travel as signed `PublicMessage` with membership tag (`PURE_PLAINTEXT` wire-format policy;
  application messages are always encrypted `PrivateMessage`). A tampered commit is thus rejected
  without consuming secret-tree secrets: with encrypted commits a corrupt copy would consume the
  generation and the good commit could no longer be decrypted (`SecretReuseError`). What the server
  sees of a commit (who joins or leaves, their public keys) it already knows because it routes the
  room; path secrets are HPKE-encrypted.
- The `Welcome` carries the tree (`ratchet_tree` extension), so a guest needs nothing else to join.

Constants:
- `CIPHERSUITE`: coroom MLS suite (the RFC 9420 mandatory one).
- `SFRAME_EXPORTER_LABEL = "coroom sframe v1"`: MLS exporter label for per-sender, per-epoch SFrame keys.

Types:
- `Member { leaf_index: u32, public_key: [u8; 32] }`: room member; `leaf_index` is its MLS tree leaf
  and identifies the sender in SFrame; `public_key` is its Ed25519 identity key.
- `MembershipChange { commit, welcome: Option, epoch, added: Option<Member> }`: result of adding or
  removing a member (host only). `commit` is broadcast to existing members; `welcome` is for the new
  member (add only); `epoch` is the new epoch, already merged on the host; `added` is the new member
  (add only).
- `Processed`: outcome of `RoomGroup::process`:
  - `Commit { epoch, added: Vec<Member>, removed: Vec<u32> }`: host commit applied; new epoch,
    media keys must be reinstalled.
  - `Removed { epoch }`: the commit removes us; the group becomes inactive and derives no more keys.
  - `Application { sender_leaf, data }`: decrypted application message from another member.
  - `Own`: our own message echoed back by the server; ignored.

## mls::error

`MlsError` (Display in English):

| variant | meaning |
|---|---|
| `Malformed(String)` | bytes are not a valid MLS message |
| `InvalidKeyPackage(String)` | invalid `KeyPackage` (signature, version or suite; "the ciphersuite is not coroom's") |
| `CredentialMismatch` | credential does not hold the same Ed25519 key the member signs with |
| `AlreadyMember` | that identity is already a member |
| `UnknownMember(u32)` | no member at that leaf |
| `CannotRemoveSelf` | the host cannot remove itself |
| `UnauthorizedCommit { sender: Option<u32> }` | a commit not from the host (sender leaf if member); also returned when a guest tries to add/remove |
| `NotAWelcome` | a `Welcome` was expected |
| `Unsupported(&'static str)` | message type the room does not accept: "external application", "standalone proposal", "external join" |
| `Inactive` | we are no longer a member (removed) |
| `Group(String)` | `openmls` rejected the operation (Debug of the openmls error) |

## mls::signer (private)

- `IdentitySigner(SigningKey)`: MLS `Signer` using the identity Ed25519 key (`SignatureScheme::ED25519`);
  `credential()` builds a `BasicCredential` whose identity equals the signature key.
- `member_key(credential_identity, signature_key)`: the member public key, only if the basic
  credential identity equals the signature key (else `CredentialMismatch`).
- `key_package_member_key`, `credential_identity`, `join_config` (pure plaintext policy, ratchet tree
  extension), `serialize`/`deserialize` (TLS, exact).

## mls::key_package

`KeyPackageBundle`: a guest's `KeyPackage` plus its private state (init and leaf keys) needed to join
with the host's `Welcome`. Debug hides contents.
- `generate(identity) -> (Vec<u8>, KeyPackageBundle)`: serialized `KeyPackage` (sent to the host over
  signalling) and the private state for `RoomGroup::join`.
- `key_package() -> &[u8]`: the serialized `KeyPackage`.

## mls::room

`RoomGroup`: one room's MLS group, same type for host and guests. Holds the provider, signer, group
and `host_leaf` (the only member allowed to commit).
- `create(identity)`: group with the host as sole member (leaf 0, epoch 0).
- `join(welcome, bundle)`: joins with the host's `Welcome` and the `KeyPackage` private state; every
  member of the received tree must satisfy credential = key. Errors: `NotAWelcome`, `Group`,
  `CredentialMismatch`. A different bundle (other `KeyPackage`) cannot open that `Welcome`.
- `add_member(key_package)` (host only): validates the `KeyPackage` (TLS, signature, version
  `Mls10`, suite), rejects duplicates (`AlreadyMember`), commits and merges. Broadcast `commit` to the
  other members and `welcome` to the new one.
- `remove_member(leaf)` (host only): `CannotRemoveSelf`, `UnknownMember`; the removed member cannot
  derive the new epoch. Broadcast `commit` to everyone (also the removed one, so it learns it is out).
- `create_message(data)`: encrypts an application message for the rest of the group (e.g. track keys
  or control notices the server must not read).
- `process(message)`: processes a host commit or another member's application message. Corrupt,
  other-epoch or other-group messages return an error and leave the state unchanged (the good
  commit still applies afterwards). Commits from a non-host sender → `UnauthorizedCommit`.

## mls::room_state

Accessors and key derivation on `RoomGroup`:
- `epoch()`, `is_active()` (`false` once removed), `members()` (by leaf; skips members whose
  credential mismatches), `own_leaf_index()`, `host_leaf_index()`, `own_public_key()`.
- `export_secret(label, context, len)`: MLS exporter (RFC 9420 §8.5) of the current epoch, zeroized;
  `Inactive` when removed.
- `media_keys() -> Vec<(leaf, MediaKey)>`: each member's SFrame base key for the current epoch, ready
  for `MediaKeyRing::install_epoch`: `export_secret("coroom sframe v1", leaf_index (u32 BE) || epoch (u64 BE), 32)`.
  Identical on all members, distinct per sender.
- `chat_key()`: the epoch chat key (`crate::chat`): `export_secret("coroom chat v1", epoch (u64 BE), 32)`.
- Debug shows epoch, own leaf and member count only.

# coroom-crypto: identity, identity::error, identity::store, identity::keyring_store

## identity

Persistent identity of a peer: an Ed25519 key pair whose SHA-256 fingerprint identifies it. The same key is
the member's MLS credential (`crate::mls`), the raw public key of the QUIC certificate and, converted to
X25519, the peer's HPKE key (`crate::hpke`). Stored in the system keyring (`KeyringStore`) or, on machines
without a keyring and in tests, in a `0600` file (`FileStore`).

| Item | Description |
|---|---|
| `PUBLIC_KEY_LENGTH` | Ed25519 public key length (32). |
| `SIGNATURE_LENGTH` | Ed25519 signature length (64). |
| `verify_signature(pk, msg, sig)` | Verifies a pure Ed25519 signature; `IdentityError::InvalidPublicKey` on bad key or bad signature. |
| `Identity` | Ed25519 key pair. The private key never leaves the type except as PKCS#8 for storage; `Debug` shows only the fingerprint. |
| `Identity::generate` | New identity from the OS RNG (`IdentityError::Random`). The seed copy is zeroized (`Zeroizing`); `SigningKey` wipes its own copy on drop. |
| `Identity::load_or_create(store)` | Loads from the store or generates, saves and returns a new one. |
| `Identity::public_key` / `fingerprint` | Raw 32-byte key / lowercase hex SHA-256 of it. |
| `Identity::sign` | Pure Ed25519 signature (RFC 8032). |
| `Identity::to_pkcs8_der` | PKCS#8 v2 DER (includes the public key), the format understood by `rustls` and the keyring. Caller must wipe the buffer. |
| `Identity::from_pkcs8_der` | Inverse; `IdentityError::Pkcs8` on invalid input. |
| `Identity::signing_key` (crate) | For crate modules that sign on behalf of the identity (MLS) or derive the X25519 key (HPKE). |
| `sha256(data)` | SHA-256 bytes (avatar versions derive from it: `coroom_proto::api::avatar_version`). |
| `sha256_fingerprint(data)` | Lowercase hex SHA-256 (64 chars): the format of every coroom fingerprint (identities and certificates over their DER). |

## identity::error

| Item | Description |
|---|---|
| `IdentityError::Random` | OS RNG did not respond. |
| `IdentityError::Pkcs8(String)` | PKCS#8 document does not hold a valid Ed25519 key (also used for internal ML-DSA/HKDF failures in `hybrid`). |
| `IdentityError::InvalidPublicKey` | Public key not 32 bytes / not a valid point, or a signature does not verify. |
| `IdentityError::Store(StoreError)` | The identity store failed; `From<StoreError>`. `source()` chains `Random` and `Store`. |
| `StoreError::Io { path, source }` | I/O failure on the identity file. |
| `StoreError::Keyring(String)` | System keyring unavailable or refused. |
| `StoreError::Encoding(String)` | Stored data is not base64 PKCS#8 / is damaged. |

## identity::store

| Item | Description |
|---|---|
| `IdentityStore` | Where the PKCS#8 DER private key lives: `load() -> Option` (`None` if nothing stored yet), `save(der)` (save or replace). |
| `FileStore` | `identity.p8` (`FILE_NAME`) inside a directory, `0600` on Unix; for machines without keyring and tests. `new(dir)` (dir created on save), `path()`. |
| `write_secret_file(path, contents)` (crate) | Writes a secret without it ever being readable by others or half-written: temp file `<path>.tmp` created with mode `0600` on Unix (mode re-applied explicitly because `mode` is ignored if the temp file already existed), `fsync`, then rename. Creates the parent directory. |

## identity::keyring_store

`KeyringStore`: identity in the system keyring (crate `keyring`): Secret Service on Linux, Credential Manager on
Windows. Stores the PKCS#8 as base64 under service `coroom` (`SERVICE`), user `identity` (`USER`).
On Linux the keyring is spoken over D-Bus with `zbus`'s blocking API, which spins its own runtime: do not call from
inside a `tokio` runtime (use `spawn_blocking` or call before starting it).

| Item | Description |
|---|---|
| `new()` / `Default` | Default entry `coroom` / `identity`. |
| `with_entry(service, user)` | Other entry (dev profiles, tests). |
| `is_available()` | `true` if the system keyring answers in this session. |
| `delete()` | Deletes the entry; a missing entry is not an error. |

# coroom-crypto: sealed

## sealed

Files sealed with an application key (Flatpak). Inside Flatpak the system keyring is not visible (it would need
`--talk-name=org.freedesktop.secrets`, which grants access to all the user's secrets). Instead the `Secret` portal
(`org.freedesktop.portal.Secret`) gives each app its own stable secret, kept by the desktop keyring.
`SealKey::derive` derives an AES-256-GCM key from it (HKDF-SHA256) and `SealedFile` stores the identity and
credentials with it in `0600` files of the sandbox data directory: on disk there is only authenticated ciphertext,
useless without the user's session.

Format: `MAGIC` = `"coroom-sealed-1\n"` ‖ random 12-byte nonce ‖ ciphertext ‖ 16-byte tag, with the secret's logical
path (`identity`, `server:<host>`) as associated data (one file cannot pose as another).

| Item | Description |
|---|---|
| `MAGIC`, `SALT` (`"coroom"`), `INFO` (`"coroom/portal-secret/seal/v1"`) (crate) | File header and HKDF salt/info of the seal key. |
| `SealKey::derive(secret)` | Requires ≥16 bytes (the portal gives 64); `StoreError::Encoding` otherwise. `Debug` hides the key. |
| `SealKey::seal(label, plaintext)` | Random nonce from the OS RNG, label as AAD. |
| `SealKey::open(label, sealed)` | Fails on missing magic, truncation (< nonce + tag) or authentication failure (other portal key, other label, tampering). |
| `SealedFile::new(path, label, key)` / `identity(dir, key)` | Sealed secret file; identity lives at `dir/identity.sealed` with label `identity`. |
| `SealedFile::load/save/delete/path` | `load` → `Ok(None)` if absent; `save` uses `write_secret_file`; `delete` tolerates absence. |
| `PartialEq for SealedFile` | Same path and label (the key is not compared). |
| `IdentityStore for SealedFile` | Delegates to `load`/`save`. |

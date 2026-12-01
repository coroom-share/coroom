# coroom-crypto: credentials

## credentials

Account credentials: the session token of each server, stored in the system keyring (service `coroom`, user
`server:<host>`) or, without keyring, in `servers/<host>.json` with `0600` inside the data directory. Inside Flatpak it
goes to `servers/<host>.sealed`, sealed with the `Secret` portal key (`crate::sealed`). The content is opaque text
for this crate (the app stores JSON with token, user and server fingerprint). Like `KeyringStore`, the Linux keyring
is blocking: do not use from inside a `tokio` runtime.

| Item | Description |
|---|---|
| `CredentialStore::Keyring { service, user }` | System keyring entry. |
| `CredentialStore::File(PathBuf)` | `0600` file. |
| `CredentialStore::Sealed(SealedFile)` | File sealed with the `Secret` portal key (Flatpak). |
| `host_file_name(host)` | Safe file name: ASCII letters/digits lowercased, `.`, `-`, `_` kept, anything else `_`; empty or all-dots names become `server`. |
| `keyring(host)` | Entry `coroom` / `server:<lowercased host>`. |
| `file(dir, host)` | `dir/servers/<host>.json`. |
| `sealed(dir, host, key)` | `dir/servers/<host>.sealed`, label `server:<host file name>`. |
| `describe()` | Human-readable location: `system keyring (service/user)`, the path, or `<path> (sealed with the Secret portal)`. |
| `load()` | `Ok(None)` if absent; `StoreError::Encoding` if not UTF-8. |
| `save(secret)` / `delete()` | Save or replace / delete (missing is not an error). |

# coroom-server: tls, tls::pem, tls::der

## tls

Server TLS certificate: persisted self-signed or the operator's PEM files, served by an own resolver (`CertResolver`) shared by QUIC and TCP. The server does not issue or renew certificates: in `files` mode it reads the PEMs at startup and the operator renews them and restarts.

- `SELF_SIGNED_CERT_FILE = "server.crt"`, `SELF_SIGNED_KEY_FILE = "server.key"` inside `COROOM_DATA_DIR`.
- `TlsMaterial { certs (chain, leaf first), key, fingerprint (SHA-256 hex of the leaf DER) }`: `load(config)` by `tls_mode` (`MissingSetting` for missing paths), `certified_key()` for rustls, `validity()` (`notBefore`, `notAfter`) in Unix seconds, `quic_server_config()` (tests and tools).
- `CertResolver`: the certificate with its fingerprint and validity for administration; always resolves to the same key.
- `quic_server_config(resolver)`: TLS 1.3 only, ALPN `h3` (the relay does not terminate QUIC: its frames are handled by the socket hook before `quinn`) and the `aws-lc-rs` provider (with the post-quantum hybrid X25519MLKEM768 key exchange first).
- `tcp_server_config(resolver)`: TLS 1.3 and 1.2, ALPN `h2` and `http/1.1`.
- Common config: without hardware AES the server imposes ChaCha20-Poly1305 even if the client prefers AES-GCM (`ignore_client_order`): the relay decrypts and re-encrypts every datagram of the room, so its CPU is the one that encrypts the most packets.

## tls::pem

- `generate_self_signed_pem(public_host)`: self-signed certificate for `public_host` (and `localhost`) plus its PEMs.
- `load_or_generate_self_signed(data_dir, host)`: reads the pair or generates it if neither exists. Nothing half-written is overwritten: with only one file, `IncompleteSelfSigned` and the operator decides what to do with the stray file.
- `read_pem(cert, key)`: reads a certificate chain and its PEM key (`Pem` error; "no certificates" if empty).
- `write_file`: creates a new file (`create_new`); a secret one is owner-only (0600) on Unix; synced.
- `self_signed_cert_path(data_dir)`: path of the self-signed certificate (used by test clients).

## tls::der

Validity of an X.509 certificate (minimal DER).
- `der_element`: reads one DER element `(tag, content, rest)`; long lengths of 1..=4 bytes.
- `der_time`: `UTCTime` (0x17, years 50-99 -> 19xx) or `GeneralizedTime` (0x18) ending in `Z`, to Unix seconds.
- `certificate_validity(der)`: `(notBefore, notAfter)` in Unix seconds; walks TBSCertificate: optional `[0]` version, serialNumber, signature, issuer, then validity. `None` on malformed input.

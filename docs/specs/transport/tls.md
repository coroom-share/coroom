# coroom-transport: tls, eyeballs, webtransport

## tls

TLS 1.3 for the QUIC connections: raw public keys between peers and trust in the server.

- **Between peers**: raw public keys (RFC 7250), as iroh does with rustls. Each end's "certificate"
  is the Ed25519 SPKI of its `Identity` and the handshake is signed with that same key (imported
  from its PKCS#8 with aws-lc-rs). Custom verifiers require certificate type `RawPublicKey` both
  ways: the client checks the server raw key is **exactly** the expected identity
  (`PeerServerVerifier`); the server requires a client certificate whose key is in the room's
  admitted set (`AdmittedClientVerifier`). With rustls 0.23 + quinn 0.11 this works end to end, so
  the planned self-signed X.509 fallback is not needed.
- **Towards the coroom server** (HTTP/3 signalling and relay) the certificate is X.509: either its
  SHA-256 fingerprint is pinned (`ServerTrust::Fingerprint`, development with a self-signed cert)
  or it is validated against trust roots (`ServerTrust::Roots`). The client presents no
  certificate: the server authenticates by token.
- Both: TLS 1.3 only, aws-lc-rs provider with the hybrid post-quantum `X25519MLKEM768` exchange
  first (rustls `prefer-post-quantum`).

Root items:

- `PublicKey = [u8; PUBLIC_KEY_LENGTH]`: Ed25519 public key of an identity.
- `PEER_SERVER_NAME = "peer.coroom.invalid"` (crate): synthetic server name of peer connections.
  No name is validated with raw keys and SNI is disabled, so it never appears in the ClientHello.
- `ED25519_SPKI_PREFIX` (private): DER prefix of an Ed25519 SPKI (RFC 8410):
  `SEQUENCE { SEQUENCE { OID 1.3.101.112 } BIT STRING }` = `30 2a 30 05 06 03 2b 65 70 03 21 00`.
- `ed25519_key_from_spki(spki)`: the key if `spki` is exactly prefix + 32 bytes, else `None`.
- `spki_from_ed25519_key(key)`: 44-byte SPKI DER.
- `peer_key_of(connection)` (crate): peer key from the raw SPKI identity quinn exposes.

## tls::provider

- `provider()`: crypto provider for every connection: aws-lc-rs with X25519MLKEM768 preferred and
  suites in the order this CPU encrypts best (`provider_for(aes_gcm_accelerated())`).
- `provider_for(aes_gcm_accelerated)`: without AES acceleration ChaCha20-Poly1305 (RFC 8439) goes
  first: in software it is several times faster than AES-GCM and table-free, so it does not leak
  timing either. With acceleration rustls order is kept (AES-GCM first). Same suite set either way.
- `aes_gcm_accelerated()`: CPU has hardware AES and carry-less multiply (GHASH): x86 `aes` +
  `pclmulqdq`; aarch64 `aes` + `pmull`; 32-bit ARM Linux reads `AT_HWCAP2` bits 0 (AES) and 1
  (PMULL) because `is_arm_feature_detected!` is unstable; `false` elsewhere. ARM boards without
  crypto extensions lack them.

## tls::identity

- `IdentityKey` (crate): local TLS material, the signing key plus its SPKI as raw "certificate".
  `new(identity)` imports the PKCS#8 and zeroes the temporary DER copy (the key already lives inside
  aws-lc-rs). `Debug` shows only the SHA-256 fingerprint of the public key, never the key material.
- `RawKeyResolver`: always serves the identity raw key, as client and as server; announces
  raw-public-keys only.

## tls::verify

- Shared helpers: signature algorithms of the aws-lc-rs default provider; TLS 1.2 signatures are
  rejected (`PeerIncompatible::Tls12NotOffered`); raw key extraction rejects intermediates
  (`UnknownIssuer`) and non-Ed25519 SPKI (`BadEncoding`); mismatches are
  `ApplicationVerificationFailure`.
- `PeerServerVerifier`: client side, the server raw key must equal the expected identity; TLS 1.3
  signatures verified against the raw key; scheme ED25519 only; requires raw public keys.

## tls::admitted

- `Admitted` (crate): shared set of identities the `Endpoint` accepts as clients (room peers):
  `insert`, `remove`, `contains` (false if the lock is poisoned).
- `AdmittedClientVerifier`: server side, client auth offered and mandatory, no root hints, raw key
  must be admitted; ED25519 only.

## tls::trust

- `ServerTrust`: how the client trusts the coroom server X.509 certificate.
  - `Fingerprint(hex)`: SHA-256 (64 hex chars) of the certificate DER; pins the self-signed
    development server (`--trust-fingerprint`). Compared lowercase. The fingerprint pins the exact
    certificate, so neither name nor expiry add anything.
  - `Roots(store)`: trust roots (the operator certificate or its authority).
  - `Inspect(inspection)`: only to check a server before trusting it ("Add server"): accepts any
    certificate and records its fingerprint and whether system roots validate it. Only used by
    `api::ApiClient::probe`, which reads `/version` and `/health` without credentials; signalling,
    relay and token requests refuse it.
- `ServerTrust::inspect()`: inspection trust plus its record.
- `ServerTrust::system_roots()`: OS roots (Windows store, distro CA bundle on Linux, honouring
  `SSL_CERT_FILE`/`SSL_CERT_DIR`) via rustls-native-certs, plus those given by the embedder with
  `set_platform_roots`. Error `Tls("no system trust roots[: detail]; use --trust-fingerprint with a
  self-signed server")` if none is usable.
- Platform roots: roots the system gives another way; on Android the authority store
  (`AndroidCAStore`, including user-installed ones) is only readable from Java and the app passes
  them in. `set_platform_roots(ders)` replaces them (may be called again when the user adds an
  authority with the app open; existing connections do not change).
  `set_platform_roots_pem(pem)`: same with concatenated PEM; returns how many are usable roots,
  unreadable or invalid blocks are skipped.
- `FingerprintVerifier`: fingerprint check; TLS 1.3 signature checked against the certificate.

## tls::inspect

- `CertificateInspection::certificate()`: last seen certificate (`None` if no handshake).
- `InspectedCertificate { fingerprint (lowercase hex SHA-256 of DER), untrusted }`: `untrusted` is
  `None` if system roots validate it for the server name, else the reason ("no system trust roots"
  when there are none).
- `InspectingVerifier`: verifies the handshake signature (the server owns the certificate key),
  validates the chain against system roots for information only, and accepts.
- `inspecting_client_config(inspection, alpns)` (crate).

## tls::configs

- `peer_server_config(identity, admitted)` (crate): server side of the peer endpoint (ALPN
  `coroom-p2p/1`). Without hardware AES the server imposes ChaCha20 even if the client prefers
  AES-GCM (`ignore_client_order`): one slow end suffices to pick the suite both encrypt well.
- `peer_client_config(identity, expected)` (crate): SNI disabled, ALPN `coroom-p2p/1`.
- `server_client_config(trust, alpn)` / `server_client_config_with(trust, alpns)` (crate; the TCP
  API offers `h2` and `http/1.1`). `Inspect` trust is refused with
  `Tls("inspection trust only serves to check a server")`.

## eyeballs

Connecting to the server over several addresses at once, staggered (Happy Eyeballs, RFC 8305):
`localhost` or a name with IPv6 and IPv4 resolves to several addresses, and trying them one after
another with each one's timeout leaves the user waiting the whole timeout when the first does not
answer (a server listening only on IPv4 with `::1` first: QUIC does not notice the ICMP port
unreachable). Each attempt starts `ATTEMPT_DELAY` after the previous one, or as soon as the previous
one fails, and the first to connect wins. The winning address is remembered per server and the next
connection starts with it (the history RFC 8305 §4 allows): only the first connection pays for the
silent attempt. With `remember_addresses_in`, also across restarts.

- `ATTEMPT_DELAY` (crate) = 250 ms: the Connection Attempt Delay recommended by RFC 8305 §5.
- `Attempt<'a, T>` (crate): boxed in-flight connection attempt future.
- `interleave(addrs)` (crate): alternates families (RFC 8305 §4) starting with the family of the
  first address the system gave: `[::1, ::2, 127.0.0.1]` -> `[::1, 127.0.0.1, ::2]`.
- Winners: in-memory map `(host, port) -> IpAddr`; the last winner is moved to the front (and with
  it its family in `interleave`) only for the same host and port.
- `remember_addresses_in(path)` (crate root re-export): store winners in `path` and load existing
  ones; must be called before the first connection (later calls change nothing). One line per
  server: `name port address`; unparsable lines are skipped. Writes go to a `.tmp` file that is then
  renamed, so the file is never half written; written only when a winner changes.
- `first_to_connect(host, addrs, attempt)` (crate): connects via the first of `addrs` that answers;
  other attempts are cancelled. If all fail, the error of the last failure (`Unreachable` with no
  addresses).

## webtransport

WebTransport client over HTTP/3 (draft-ietf-webtrans-http3) on top of a `quinn::Connection`.
WebTransport is still an IETF draft (`docs/development/architecture-stack.md`). The server uses `h3-webtransport`
0.1.2, same family as `h3` 0.0.8. On the client, `wtransport` creates its own `quinn::Endpoint` and
socket, but the design requires signalling to leave **from the same socket** as media (so `Observed`
is the reflected address useful for NAT punching); the `h3` client cannot announce
`SETTINGS_ENABLE_WEBTRANSPORT` either. So this module implements the minimal client side directly on
the `Endpoint` connection, with the QPACK codec of `wtransport-proto` (same family as `wtransport`):

1. unidirectional control stream with `SETTINGS` (QPACK without dynamic table, HTTP/3 datagrams and
   WebTransport enabled);
2. wait for the server `SETTINGS` and check it supports WebTransport;
3. extended `CONNECT` (`:protocol = webtransport`, `:scheme https`, `:authority`, `:path`) on a
   bidirectional stream that stays open as the session stream; non-HEADERS frames (grease or other
   extensions) before the response are ignored; the status must be `200`;
4. every bidirectional session stream starts with `WEBTRANSPORT_STREAM (0x41)` and the session id
   (the CONNECT stream id).

- `HANDSHAKE_TIMEOUT` = 10 s for the server `SETTINGS` and for the `CONNECT` response.
- `Session` (crate): `connect(conn, authority, path)`, `connection()`, `open_bi()`. Errors:
  `Timeout("server HTTP/3 SETTINGS")`, `Protocol("the server does not support WebTransport")`,
  `Timeout("WebTransport CONNECT response")`, `Protocol("QPACK: ...")`,
  `Protocol("the server refused the WebTransport session (status X|unknown)")`.
- Server unidirectional streams: the control stream's `SETTINGS` are forwarded once; a control
  stream that does not start with `SETTINGS` stops the reader; other streams are drained without
  closing them (QPACK without dynamic table sends nothing useful).

## webtransport::wire

- HTTP/3 (RFC 9114) and WebTransport codes: control stream type `0x00`; frames HEADERS `0x01`,
  SETTINGS `0x04`, WEBTRANSPORT_STREAM `0x41`. Client settings: QPACK_MAX_TABLE_CAPACITY `0x01` = 0,
  QPACK_BLOCKED_STREAMS `0x07` = 0, H3_DATAGRAM `0x33` = 1, ENABLE_WEBTRANSPORT `0x2b603742` = 1,
  WEBTRANSPORT_MAX_SESSIONS of drafts 02-06 (the one `h3` uses) `0x2b603743` = 1 and of draft 07 on
  `0xc671706a` = 1.
- Server support: ENABLE_WEBTRANSPORT or either MAX_SESSIONS with a value > 0; a truncated settings
  payload means unsupported.
- Max accepted server frame: 64 KiB (`Protocol("HTTP/3 frame of N bytes")` beyond).
- QUIC variable-length integers (RFC 9000 §16): 1/2/4/8 bytes by the two top bits; decoding returns
  `(value, bytes used)` or `None` if truncated; the RFC 9000 §A.1 examples hold (`9d 7f 3e 7d` =
  494878333, `7b bd` = 15293). Stream read error `Protocol("invalid QUIC varint")`.

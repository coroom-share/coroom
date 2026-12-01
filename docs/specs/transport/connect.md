# coroom-transport: connect

## connect

NAT hole punching and relay connection.

`Connector::connect` launches in parallel a QUIC `connect` to each remote candidate (global IPv6
first, then public IPv4, usually the reflected one the server reports with `Observed`, then carrier
NAT, then local ones) while accepting incoming connections from the same peer on the same socket:
that is the simultaneous open that opens both NATs. The first established and verified connection
(TLS with the expected identity) wins; if one is established in each direction, both sides keep the
one initiated by the peer with the **smaller key**, with a `PREFER_GRACE` window so they agree. The
rest are closed (`duplicate connection`). If nothing arrives within `PUNCH_TIMEOUT`, the relay
connection is used; it is opened **at the same time** as the punch (from the first instant, not when
the deadline expires): if the direct one arrives the relay one is closed, otherwise it is already up
and its round trips are not added to the 3 s of punching. Candidates the other end announces later
(the WAN address its router opens after a couple of seconds) enter via `connect_with` while the
punch lasts.

Relay: the `Endpoint` binds to the relay with the signalling `RelayToken` (`Endpoint::bind_relay`)
and every room peer gets a virtual address (`virtual_addr`). The relayed connection is the same peer
connection as a direct one (`coroom-p2p/1`, TLS with both identities), only through that address:
the relay forwards packets without decrypting them. Both ends open it and keep the smaller-key
peer's, as with direct ones.

| Constant | Value | Meaning |
|---|---|---|
| `PUNCH_TIMEOUT` | 3 s | simultaneous open before falling back to the relay; also how long late incoming duplicates are closed afterwards |
| `PREFER_GRACE` | 250 ms | wait for the preferred connection when the first to arrive is not it |
| `ATTEMPT_STAGGER` (private) | 10 ms | spacing between candidate attempts, in preference order |
| `RELAY_GRACE` | 5 s | extra wait for the relay connection when the punch expires with neither direct nor relay (relay slow to bind or answer); the relay attempt timeout is `timeout + RELAY_GRACE` |

- `ExtraCandidates = mpsc::UnboundedReceiver<Vec<SocketAddr>>`: candidates arriving mid-punch (a
  second signalling `Candidates` with the router WAN address).
- `RelayInfo { addr, token, max_kbps }`: from the `RelayToken`. `addr` is the server UDP address
  signalling came from (`SignalClient::server_addr`), served on the same socket; `max_kbps` is the
  per-guest video limit through the relay (`0` = unlimited). `params()` -> `RelayParams` for
  `Endpoint::bind_relay`.
- `virtual_addr` re-exported from `socket`.

## connect::report

- `CandidateClass` in try order: `Ipv6Global` ("global IPv6"), `Ipv4Public` ("public IPv4", usually
  the server-reflected one), `CarrierNat` ("carrier IPv4 (CGNAT)": 100.64.0.0/10, the WAN of a router
  behind CGNAT with its port open, reachable from the same carrier's other customers), `Private`
  ("local network", same network only).
- `CandidateOutcome`: `Connected` ("connected": the connection in use came through this address),
  `Duplicate` ("answered, another was chosen": the smaller-key one won), `Failed(err)`
  ("failed: {err}": refused, other identity, network error), `NoResponse` ("no response": nothing in
  `PUNCH_TIMEOUT`, typical behind a NAT that does not open, CGNAT), `Cancelled` ("not tried": the
  punch ended before its turn or answer).
- `CandidateReport { addr, class, outcome }`: `Display` is `"{addr} ({class}): {outcome}"`, for
  route diagnostics.
- `DirectAttempt { connection, candidates }`: connection is the direct one if any, else the relay
  one if any; candidates in try order. `relay_reason()` explains to the user why there was no
  direct connection:
  - no candidates: "the other end announced no addresses";
  - no failures, only local: "only local network addresses and none answered";
  - no failures, carrier NAT present: "no address answered, not even the router's opened behind the
    carrier NAT (CGNAT): the carrier does not pass traffic between its customers";
  - no failures, public present: "no address answered: the NAT of one of the two does not open
    (CGNAT)";
  - otherwise "{failed} of {total} addresses failed".

  The desktop app maps these by substring (`CGNAT`, `local network`, `announced no`, `requested`) to
  short localized labels (`apps/desktop/src/ui/screens/guest/pill.rs`, `short_relay_reason`).
- `Established { connection, path, candidates, relay_reason }`: candidates empty if it went to the
  relay without trying; `relay_reason` set when relayed.

## connect::candidates

- Link-local: IPv4 169.254/16, IPv6 fe80::/10. Carrier NAT: 100.64.0.0/10 (RFC 6598). Private:
  IPv4 private, loopback, link-local, carrier NAT; IPv6 loopback, link-local, ULA fc00::/7.
- `local_candidates(endpoint)`: interface addresses with the endpoint port, without loopback,
  unspecified, multicast or link-local; IPv6 only with a dual-stack socket; sorted, deduplicated.
  If the endpoint listens on a concrete IP, only that one (canonical).
- `candidate_class(addr)`; `order_candidates(addrs)`: canonicalize, stable sort by class
  (IPv6 global, IPv4 public, carrier, private/local), deduplicate keeping the first.

## connect::connector

- `Connector::new(endpoint)` with `PUNCH_TIMEOUT`; `with_timeout(d)`; `force_relay(bool)` skips the
  direct connection and always uses the relay (`--force-relay`), with relay reason
  "relay use was requested".
- `connect(peer, candidates, relay)` = `connect_with(.., None)`. `relay` is the peer's virtual
  address.
- `connect_with(peer, candidates, relay, extra)`: first **admits `peer`** on the endpoint before
  launching any attempt: if the other end calls before ours start, its handshake already passes
  client verification (in TLS 1.3 the client considers the connection up before the server validates
  its certificate, so a late rejection would break the simultaneous open). The session also admits it
  when announcing its candidates; repeating does no harm. `Err(Unreachable)` when nothing connects.
- `try_direct(peer, candidates, relay)`: the punch with per-candidate results and, without direct,
  the relay connection.

## connect::punch

`try_direct_with(peer, candidates, relay, extra)`: like `try_direct`, also trying candidates arriving
on `extra` before the deadline (without extending it: a candidate arriving at 2 s still has 1 s, ample
for a QUIC handshake). The relay connection is opened both ways from the start and set aside: used
only if the deadline passes without direct (or immediately if there is no direct candidate to wait
for). Between the two relay connections the smaller-key peer's wins, as with direct ones; once in the
relay grace period the preferred relay connection is taken without waiting. The relay attempt's
result index lies outside the candidate list. Each attempt reports its outcome before handing over
the connection, so the reports read after the loop are complete.

## connect::settle

- Candidate reports: start as `Cancelled`, filled from attempt results; the chosen direct
  connection marks its address `Connected`, or the first of its class if it came from an address not
  in the list (the peer NAT rewrote the port).
- Late incoming connections from the same peer, other than the chosen one, keep being closed for
  `PUNCH_TIMEOUT`; then the endpoint forgets the peer waiter.

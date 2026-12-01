# coroom-transport: nat

## nat

Opens the UDP port of the `Endpoint` (`crate::quic::Endpoint`) on the local network router, so the
other end can come in directly when simultaneous NAT opening is not enough. Behind carrier-grade
NAT (CGNAT) the reflexive address seen by the server is useless, but the router WAN address with its
port open is reachable from other clients of the same carrier; with a public IP on the router, from
anywhere.

`Mapper::map` reads the gateway from the system routing table (never assumes it), requests the
mapping via **PCP** (RFC 6887; if the router only understands **NAT-PMP**, RFC 6886, it continues
with that) and via **UPnP IGD** concurrently, and keeps whichever is granted first. The mapping
(`PortMapping`) is renewed at half its lifetime and deleted on drop. What the router answered is
kept in `MappingReport`: `coroom doctor` shows it and it explains why traffic falls back to the
relay.

| Item | Description |
|---|---|
| `GATEWAY_PORT = 5351` | UDP port of PCP and NAT-PMP on the gateway. |
| `MAPPING_LIFETIME = 7200 s` | Lifetime requested (renewed at half). |
| `MAPPING_TIMEOUT = 2000 ms` | How long to wait for the router: UPnP answers within 1 s (`MX: 1`); PCP and NAT-PMP within milliseconds or never. |
| Re-exports | `DefaultRoute`, `default_gateway`, `default_route`, `set_default_route` (gateway); `Mapper` (mapper); `NATPMP_EXTERNAL_REQUEST`, `NatPmpResponse`, `PCP_OP_MAP`, `PCP_VERSION`, `PcpMapResponse`, `natpmp_map_request`, `parse_natpmp`, `parse_pcp_map`, `pcp_map_request` (pmp); `PortMapping`, `wait_for_deletions` (port_mapping); `Mapping`, `MappingOutcome`, `MappingProtocol`, `MappingReport`, `RouterInspection` (report); `SSDP_MULTICAST`, `location_from_response`, `search_request`, `xml_text` (upnp). |


### nat::report

| Item | Description |
|---|---|
| `MappingProtocol::{Pcp, NatPmp, Upnp}` | Protocol the router answered with (RFC 6887, RFC 6886, UPnP Internet Gateway Device). `Display`: `PCP`, `NAT-PMP`, `UPnP`. |
| `Mapping { external, protocol, lifetime }` | Granted mapping: router WAN address and open port; protocol; granted lifetime (`None` = permanent, UPnP routers without leases). |
| `MappingOutcome` | `Mapped(Mapping)`; `ExternalOnly { external, protocol, error }` (router told its WAN address but did not grant the mapping, and why); `NoGateway(String)` (no IPv4 default route, or no way to read it here); `NoResponse` (nobody answered in time: no UPnP, NAT-PMP or PCP, or disabled); `Refused(String)` (router answered with an error). |
| `MappingReport { gateway, internal, outcome }` | Result for diagnostics: gateway asked, local address asked to open, outcome. `mapping()` returns the mapping if any; `external_ip()` the WAN address if the router told it (with or without mapping). |
| `Display for MappingReport` | English sentences: "UDP port P opened on router G via PROTO: EXT (LIFETIME)", "router G (PROTO) did not open UDP port P: ERR; its external address is EXT", "no IPv4 gateway: ERR", "router G did not answer UPnP, NAT-PMP or PCP (disabled or unsupported)", "router G did not open UDP port P: ERR". Unknown gateway prints `unknown`; lifetime prints `permanent`, `N h` (≥ 3600 s), `N min` (≥ 60 s) or `N s`. |
| `RouterInspection { gateway, answers }` | What the router says without opening anything (`Mapper::inspect`): gateway or why it was not found; protocols that answered with the external address each gave. `Display` ends with "no port was opened: the room opens it when it opens". |

### nat::lease (crate-private)

- `Failure::{NoResponse, Refused { protocol, error, external }}`: why one protocol failed. No answer
  (or an ICMP saying there is no server); or an error answer, with the external address if the
  router had told it.
- `Lease::{Pcp, NatPmp, Upnp}`: what is needed to renew and delete a mapping (gateway, client,
  nonce, internal/external ports, UPnP control and lease seconds). `renew` and `delete_blocking`
  dispatch to `pmp` or `upnp`.
- `lifetime_secs(Duration) -> u32`: seconds saturated to `u32::MAX`.
- `combine(failures) -> MappingOutcome`: summary when no protocol granted the mapping. No refusals →
  `NoResponse`; a refusal carrying an external address → `ExternalOnly`; otherwise
  `Refused("PROTO: error; PROTO: error")`.


### nat::mapper

`Mapper` asks the router to open a UDP port. Builder: `new()`/`default()` (system routing table
gateway, SSDP multicast, `MAPPING_LIFETIME`, `MAPPING_TIMEOUT`), `with_gateway(addr)` (a specific
PCP/NAT-PMP server instead of the system gateway, for tests), `with_ssdp(addr)` (SSDP search target,
unicast in tests), `with_lifetime`, `with_timeout`.

- Routing table reads are blocking system calls (netlink, `GetIpForwardTable2`): they run on a
  blocking thread of the runtime, away from the runtime threads that carry media, or inline when
  there is no runtime. A failed blocking task yields "the system read failed: …".
- `inspect() -> RouterInspection`: asks the router for its external address via NAT-PMP and UPnP
  concurrently, **without opening any port**. Used by `coroom doctor`, which must not leave rules
  on the router.
- `map(internal_port) -> PortMapping`: requests opening UDP `internal_port` of this host via
  PCP/NAT-PMP and UPnP concurrently until the deadline; the first grant wins, otherwise the
  failures are combined. Always returns a `PortMapping`; without a mapping it only carries the
  report (`NoGateway` when the gateway or the local address towards it cannot be found).

### nat::port_mapping

| Item | Description |
|---|---|
| `PortMapping` | A live mapping (or the report of why there is none). Renews itself and is deleted on drop. `report()`, `mapping()`. |
| Renewal | Spawned only when the grant has a lifetime: sleeps half the granted lifetime and renews; `Ok(None)` (permanent) stops; on error retries after `min(2 × RENEW_RETRY, granted)` with `RENEW_RETRY = 60 s`. |
| Drop | Aborts renewal. Deletion runs outside the runtime (the session may be shutting down) on a short blocking thread named `coroom-nat-delete`, counted in a global `(Mutex<usize>, Condvar)` of pending deletions. Poisoned locks are recovered. |
| `wait_for_deletions(timeout) -> bool` | Waits up to `timeout` for pending deletions of dropped mappings. Must be called before the process exits: otherwise the port stays open on the router, and on routers that only support permanent mappings, forever. `false` if some did not finish in time. |


### nat::gateway

IPv4 default route of the system, read from its routing table (never assumed): the gateway, the
MTU of the adapter it leaves through and the local address used to talk to it.

| Item | Description |
|---|---|
| `DefaultRoute { gateway, mtu }` | Gateway (lowest metric if several); MTU of the outgoing adapter if the system reports it. |
| `set_default_route(Option<DefaultRoute>)` | Route supplied by the embedder when the system does not allow reading its routing table: on Android `/proc/net/route` is off-limits to apps and the route comes from `ConnectivityManager` (the app updates it on every network change). When set, it overrides the system table. `None` clears it. |
| `default_route()` / `default_gateway()` | Injected route if any, otherwise the platform backend. Errors are `String`. |
| `local_ip_towards(gateway)` (crate) | Local IPv4 the system uses to reach `gateway`: the address of a UDP socket connected to `gateway:5351` (nothing is sent). Error "the system gives no IPv4 address towards G (…)" if unspecified or IPv6. |
| Other systems | "the routing table cannot be read on this system and the application has not set the route yet". |

### nat::gateway::linux

`default_route` reads `/proc/net/route` and the MTU from `/sys/class/net/<iface>/mtu`.
`parse_proc_route(text) -> Option<(Ipv4Addr, iface)>`: the row with destination `00000000` and
flags `RTF_UP | RTF_GATEWAY`, lowest metric, with its interface. Addresses are hex in host byte
order. Error "no IPv4 default route".


### nat::gateway::win32

Not compiled on Linux. `default_route`: the `0.0.0.0/0` row with the lowest metric from
`GetIpForwardTable2` (skipping loopback and non-IPv4 next hops and unspecified gateways), and the
MTU of its adapter. `adapter_mtu(index)`: walks `GetAdaptersAddresses` (skipping unicast, anycast,
multicast and DNS data) up to 3 times, growing the buffer on `ERROR_BUFFER_OVERFLOW`; the buffer is
a `Vec<u64>` so it is 8-byte aligned as `IP_ADAPTER_ADDRESSES_LH` requires.

### nat::pmp

PCP (RFC 6887) and NAT-PMP (RFC 6886): one UDP request to port 5351 of the gateway. PCP goes first;
a router that only understands NAT-PMP answers "unsupported version" (in NAT-PMP format) and the
client continues with NAT-PMP. Requests are repeated with doubling waits (250 ms, 500 ms, … capped
at 2 s) until the deadline; an ICMP port unreachable stops at once. `FIRST_RETRY = 250 ms`;
`BLOCKING_TIMEOUT = 1 s` for blocking operations (deletion on drop).

### nat::pmp::pcp

| Item | Description |
|---|---|
| `PCP_VERSION = 2`, `PCP_OP_MAP = 1`, `PROTO_UDP = 17` | Version, MAP opcode, UDP protocol number in MAP. |
| `pcp_map_request(client, nonce, internal, suggested, lifetime_s) -> [u8; 60]` | MAP request: version, opcode, lifetime (BE) at 4..8, client IPv4-mapped IPv6 at 8..24, nonce at 24..36, protocol at 36, internal port 40..42, suggested external port 42..44, suggested external IPv4-mapped address 44..60. |
| `PcpMapResponse { result, lifetime_s, nonce, internal, external }` | MAP response; result 0 = granted. |
| `parse_pcp_map(bytes)` | Requires ≥ 60 bytes, version 2 and opcode `MAP | 0x80`; non-IPv4-mapped external addresses read as `0.0.0.0`. Errors: "PCP response of N bytes", "PCP version V", "PCP opcode 0x..". |
| `pcp_result_text(code)` | RFC 6887 §7.4 result codes 0–13 in English ("granted", "unsupported version", "not authorized", …), else "unknown error". |


### nat::pmp::natpmp

| Item | Description |
|---|---|
| `NATPMP_EXTERNAL_REQUEST = [0, 0]` | External address request. |
| `natpmp_map_request(internal, suggested_external, lifetime_s) -> [u8; 12]` | UDP mapping request (opcode 1). |
| `NatPmpResponse` | `External { result, ip }` (opcode 128, ≥ 12 bytes); `Map { result, internal, external, lifetime_s }` (opcode 129, ≥ 16 bytes); `Error { result }` for any other opcode with a non-zero result (e.g. PCP sent to a NAT-PMP router). |
| `parse_natpmp(bytes)` | Requires ≥ 8 bytes and version 0. Errors: "NAT-PMP response of N bytes", "NAT-PMP version V", "NAT-PMP opcode N". |
| `natpmp_result_text(code)` | RFC 6886 §3.5 codes 0–5 in English, else "unknown error". |

### nat::pmp::client

- Nonce: 12 random bytes; without a randomness source it comes from the clock (it only protects
  against stale replies).
- `external(gateway, deadline) -> Option<Ipv4Addr>`: NAT-PMP external address only, opening
  nothing; `None` on no answer or ICMP unreachable.
- `map(gateway, internal, lifetime, deadline)`: in PCP mode sends a MAP request (suggested external
  `0.0.0.0:0`); in NAT-PMP mode sends the external address request and the map request (external
  port = internal port). Socket bind/connect failures are `Refused` under PCP with "UDP socket: …";
  send failures and ICMP unreachable are `NoResponse`. On deadline: `Refused` under NAT-PMP with
  "no answer to the mapping request" if the external address was learnt, else `NoResponse`.


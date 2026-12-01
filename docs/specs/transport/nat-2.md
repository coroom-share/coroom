# coroom-transport: nat

## nat (continued)

### nat::pmp::reply

`Exchange` holds the request state (gateway, internal address, nonce, `Mode::{Pcp, NatPmp}`,
learnt external IP and NAT-PMP mapping) and classifies each reply into `Step::{Wait, Switch,
Done(result)}`:

- PCP replies with another nonce or internal port are ignored; result 0 grants a `Pcp` lease;
  result 1 switches to NAT-PMP; other results refuse with "TEXT (code N)".
- NAT-PMP "unsupported version" (result 1) while in PCP mode switches; external address and map
  replies with result 0 (map matching the internal port) are accumulated; both together grant a
  `NatPmp` lease; any other result refuses with "TEXT (code N)" carrying the learnt external IP.
- After a switch the retry wait restarts from `FIRST_RETRY` (then doubles before the next send).

### nat::pmp::lease

- `renew(lease, lifetime)`: resends the PCP MAP (same nonce, suggested = current external) or the
  NAT-PMP map (suggested = current external port), up to 4 tries with doubling waits; returns the
  granted lifetime or the result text; "no answer to the renewal"; "neither PCP nor NAT-PMP" for a
  UPnP lease.
- `delete_blocking(lease)`: lifetime 0 request (PCP: same nonce, suggested `0.0.0.0:0`; NAT-PMP:
  external port 0), up to 2 sends, waiting at most `BLOCKING_TIMEOUT` for a reply.


### nat::upnp

UPnP IGD: SSDP search for the gateway (`InternetGatewayDevice`), device description over HTTP, and
`AddPortMapping`, `GetExternalIPAddress` and `DeletePortMapping` over SOAP on its
`WANIPConnection` (2 or 1) or `WANPPPConnection` service. Own minimal HTTP/1.1: one request per
connection, with `Content-Length` or `chunked` in the response.

| Item | Description |
|---|---|
| `SSDP_MULTICAST = 239.255.255.250:1900` | SSDP multicast address. |
| `SERVICES` | Port-opening services by preference: `WANIPConnection:2`, `WANIPConnection:1`, `WANPPPConnection:1`. |
| `DESCRIPTION = "coroom"` | Mapping description on the router. |
| `PORT_ATTEMPTS = 3` | External port attempts when the requested one is taken. |
| `BLOCKING_TIMEOUT = 1 s`, `MAX_RESPONSE = 256 KiB` | Blocking deletion timeout; max accepted HTTP response. |
| `renew(lease, lifetime)` | Another identical `AddPortMapping` with a 5 s deadline; `Ok(None)` for permanent leases (`lease_s == 0`); "not UPnP" for other leases. |
| `delete_blocking(lease)` | `DeletePortMapping` (remote host empty, external port, UDP), blocking. |

### nat::upnp::url

`Url { host, port, path }` for `http://host:port/path`: name or IP (IPv6 in brackets), port (80 by
default), path with leading `/` (and query). `parse` errors: "not an http URL", "invalid port in",
"URL without host". `authority()` = `host:port` for the `HOST` header. `join(reference)` resolves
an absolute URL, an absolute path or a relative path against this URL. `Display` prints
`http://host:port/path`.


### nat::upnp::description

- `Control { url, service }`: the router service that opens ports: SOAP control URL and service
  type.
- `search_request(target)`: SSDP `M-SEARCH` for `InternetGatewayDevice:1` with `MX: 1`.
- `location_from_response(text)`: the `LOCATION` header (case-insensitive) of an SSDP response.
- `xml_text(xml, tag)`: trimmed text of the first `<tag>…</tag>` (no attributes or namespaces).
- `control_from_description(xml, location)`: the best-ranked port-opening service of the device
  description, with its control URL resolved against `URLBase` if present (and parseable) or
  `location`. Error "the router announces neither WANIPConnection nor WANPPPConnection".

### nat::upnp::http

- `HttpResponse { status, body }`; `request_bytes(method, url, headers, body)`: HTTP/1.1 request
  with `HOST`, `Content-Length`, `Connection: close`, `User-Agent: coroom`.
- `parse_http(buf, eof)`: `Ok(None)` while incomplete (`eof` says the connection closed, then the
  body is whatever arrived). Handles `chunked` (chunk extensions ignored) and `Content-Length`.
  Errors: "incomplete HTTP response", "invalid HTTP headers", "invalid HTTP status line",
  "incomplete chunked HTTP response", "incomplete HTTP body", "invalid chunk", "invalid chunk size".
- `exchange(url, request, deadline)` (async) and `exchange_blocking(url, request, timeout)` (for
  deletion on drop): one request per TCP connection, read until parsed; "response too large" above
  `MAX_RESPONSE`; timeout messages "no connection to H in time", "could not send the request in
  time", "the router did not answer in time"; "H does not resolve".


### nat::upnp::soap

- `soap_request(control, action, args)`: SOAP envelope POST with XML-escaped arguments and
  `SOAPACTION: "service#action"`.
- `SoapError { code, text }`: UPnP `errorCode` (718: port taken, 725: only permanent leases, …) and
  user text; `Display` "TEXT (UPnP code N)".
- `soap_result(response)`: body on HTTP 200; otherwise maps 718 → "the external port is already
  mapped to another host", 725 → "the router only supports permanent mappings", 729 → "the port is
  managed by another router mechanism", 606 or 501 without description → "the router does not
  allow opening ports", else the `errorDescription` or "HTTP N".
- `mapping_args(internal, external, lease_s)`: `AddPortMapping` arguments (empty remote host, UDP,
  enabled, description `coroom`).
- `external_ip(control, deadline)`: `GetExternalIPAddress`; errors "no NewExternalIPAddress",
  "invalid external address: …", "the router has no WAN connection" (0.0.0.0).
- `add_mapping(control, internal, external, lease_s, deadline)`.

### nat::upnp::client

- `discover`: binds UDP on the local address, multicast TTL 2, sends the search twice 150 ms apart
  and returns the first `LOCATION`; socket or send errors and the deadline are `NoResponse`.
- `find_control`: discovery, description fetch ("router description: …") and control lookup.
- `external(ssdp, local, deadline)`: external address only, opening nothing.
- `map(ssdp, internal, lifetime, deadline)`: external address ("external address: …"), then
  `AddPortMapping` with external port = internal port. On 725 retries with lease 0 (permanent); on
  718 retries with a random port in 49152–65535 (up to `PORT_ATTEMPTS`); other errors refuse with
  the external IP. Granted lifetime is `None` for lease 0.

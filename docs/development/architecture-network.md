# How clients connect

Part of the [architecture](architecture.md) (§4).

```
Guest ── HTTP/3 + WebTransport ──▶ Server (UDP) ◀── HTTP/3 + WebTransport ── Host
  │                                API, /admin, signaling,                    │
  │                                relay (forwards UDP, never decrypts)       │
  └═══════════ direct peer QUIC, or the same QUIC through the relay ══════════┘
```

## One UDP port
The server socket splits, by the first byte of each datagram, QUIC packets (all with the fixed bit
`0x40`: Coroom endpoints do not grease it, RFC 9287) from relay frames (`0b00xx_xxxx`,
`proto::relay`); QUIC goes to `h3` (REST API, the administration interface and the WebTransport
signaling sessions on `/signal`). TCP with HTTP/2 and TLS remains for clients without HTTP/3 and to
announce `Alt-Svc`. With Docker, the host ports are `COROOM_PUBLIC_UDP_PORT` and
`COROOM_PUBLIC_TCP_PORT` (443 by default); in development, UDP 4433 and TCP 8443.

## Signaling
An authenticated WebTransport session carries network candidates, public keys, and MLS/HPKE
messages encrypted for their recipients; the server only routes and never interprets MLS or media.

## Direct connection
Signaling leaves from the same `quinn::Endpoint` as the media, so the server returns the reflexive
address (`Observed`) of the real socket. At startup each peer also asks its router (the default
gateway) to open the socket's port, over PCP (RFC 6887), NAT-PMP (RFC 6886) and UPnP IGD at once,
and announces the router's WAN address with the open port: behind a carrier-grade NAT the reflexive
address is useless, but the WAN address (100.64.0.0/10) is reachable from other clients of the same
carrier. The mapping is renewed at half its lifetime and deleted on close. Each peer exchanges
candidates and dials all of them in parallel (IPv6 first, then reflexive, then the carrier WAN,
then local) while accepting incoming ones, with a 3 s open timeout; the first connection with a
verified identity wins.

## Relay fallback
With the room's `RelayToken`, each peer **binds** to the relay from its media socket, at the
address it used to reach the server: the relay listens on the same UDP socket as signaling, so a
LAN, VPN or public address all work without configuration (`Allocate` → `Challenge` with a
stateless cookie bound to its address → `Bind` signed with the token → `Bound` signed by the relay;
the token never travels), and refreshes it every 10 s. Remote peers get a virtual address
(240.0.0.0/4) on the socket: what `quinn` sends there leaves as `Data` toward the relay, which
rewrites it with the source peer and forwards it unchanged.

The peer connection (`coroom-p2p/1`, TLS with the identities) is **end to end**: the relay neither
terminates nor decrypts it, does not see media headers, and its per-packet cost is a receive and a
send (with GSO and GRO). It only links the host with the guests of their room; the host uploads one
copy per guest, as in direct mode, and NACKs, rate control and RTT are end to end. The relay
connection opens in parallel with the simultaneous open and is set aside: it is used when the
direct one does not arrive in time, without adding its round trips. It has per-account quotas, a
per-guest and per-direction limit (`COROOM_RELAY_MAX_KBPS`), and the operator decides whether to
enable it. QUIC migrates the path when the network changes and the guest reconnects by itself.

## Accounts per server
No public registration. The first administrator is created in `/admin` on first start; then,
depending on `COROOM_REGISTRATION`, the administrator issues single-use invitation codes that
expire after 72 h (`invite`, the default) or creates accounts directly (`admin`). Passwords with
Argon2id; opaque 30-day session tokens, one per device.

## Device identity
An Ed25519 key pair generated on first start and kept in the system keyring (or sealed with the
`Secret` portal in Flatpak). It is the MLS credential and the raw key of the QUIC certificate; the
device is linked to the account by signing a challenge, and only linked keys open signaling and the
relay. A key belongs to one account: if the machine signs into another account on the same server,
the key moves to it and the previous account loses the device and its session. Two friends verify
their keys with a safety number.

## Friends and rooms
Friendship by request, with presence. A room has one host and N guests, opens with a short
temporary code or an invitation to friends, and is an MLS group. Per-guest permissions (gamepad
slot, keyboard and mouse, view only), entry approval, pause, kick (new MLS epoch) and optional
voice.

## Room chat
Plain text (up to 2,000 characters, with system emoji) over the control stream, as a star: the
guest sends a message to the host (`ControlMessage::Chat`), and the host, who sets the order, adds
author and time and forwards it to everyone, the author included (so everyone sees the same order).
It works as soon as there is a control stream and keys, in the waiting room, before video. History
lives only in the host's memory while the room lasts: whoever joins receives the last 50 in a
`ChatHistory`; `ChatClear` empties it for everyone; kicking someone does not delete what they
wrote. Limit of 10 messages per 10 s per person: the host drops the excess and the client refuses it
first. Nothing goes to disk or to the server; system notices (joins, leaves, permissions) do not
travel through the chat.

A message may carry one picture: a still one (JPEG or PNG, up to 2 MiB and 4 Mi pixels) or an
animated GIF (up to 8 MiB and 2 Mi pixels). The application prepares it before sending: a still
one is scaled down to the limits and an animation over them is refused; both are written again
without metadata, with a tiny preview that travels in the message. The picture never
goes on the control stream. Whoever sends it seals it with a key of its own and uploads it to the
host on a stream of its own (`coroom_proto::blob`); the key travels inside the sealed message, so
the host stores and the relay forwards bytes that only room members open. The host keeps the
pictures of the last 50 messages, sealed and in memory (up to 64 MiB, oldest out first), and each
member fetches them one at a time: at once for live messages, the newest 8 of a history, the rest
on request. Transfers are paced under what video is using (`coroom_transport::bulk`), and QUIC
sends media datagrams ahead of stream data, so a picture does not disturb the game. Limit of 8
pictures and 32 MiB per minute per person.

## Security in transit
Every connection runs over QUIC with TLS 1.3 and a hybrid post-quantum key exchange (also through
the relay, which only forwards its packets), and above it the content is end-to-end encrypted: the
room is an MLS group whose joins and leaves rotate the key with forward secrecy; each sender's
SFrame keys derive from the MLS exporter and the epoch travels in the header, so rotation never
blocks the stream; input uses a pairwise HPKE key with X-Wing, so no guest can read or forge
another's. The relay does not even see media headers, and the SFrame layer sits above QUIC on both
paths. Chat is sealed with AES-256-GCM and a per-epoch group key (MLS exporter `coroom chat v1`):
neither the forwarding host nor the relay reads it, and whoever leaves stops reading what is
written after; the host sets authorship. Each chat picture is sealed with its own random key, which
travels only inside the sealed message. The main known limit is that the server acts as the key
directory: the safety number mitigates it, and comparing it the first time is advisable. Details in
[security](security.md).

# Security

Security review of Coroom, done on its code. Method: reading the code of each layer, tests for every
property stated here, fuzzing of everything that parses data from the network (`fuzz/`) and the
network matrix with loss and jitter. Each finding carries its risk, the fix made (or why it was not
made) and the test that covers it.

This document is split into several files:

- [`security.md`](security.md) (this file): summary of the findings and §1 threat model.
- [`security-review.md`](security-review.md): §2 review by layer, cryptography: identity and secret
  storage, key and nonce derivation, epoch rotation, anti-replay windows, identity binding in TLS
  and safety number, signature domains (§2.1–§2.6).
- [`security-review-server.md`](security-review-server.md): §2 review by layer, server and API:
  rate, size and time limits, administration and HTTP headers, logging without secrets, avatars
  (§2.7–§2.9, §2.14).
- [`security-review-code.md`](security-review-code.md): §2 review by layer, code and devices:
  post-quantum signatures, `unsafe` code, raw gamepads, dependencies (§2.10–§2.13).
- [`security-findings.md`](security-findings.md): §3 fuzzing, §4 findings, §5 other (robustness)
  findings.

Related: [`architecture.md`](architecture.md) (§2 latency budget, §5 layering),
[`architecture-stack.md`](architecture-stack.md) (§3 stack) and
[`architecture-network.md`](architecture-network.md) (§4 how clients connect).

Summary of the findings (details in [§4](security-findings.md#4-findings)):

| Id | Layer | Finding | Risk | Status |
|---|---|---|---|---|
| M-1 | Media | The receiver reserved memory without bound with hostile groups (~1.5 GB with 1,024 datagrams) | High (memory DoS of a guest by a malicious peer or relay) | Fixed |
| S-2 | Signalling | Messages of up to 1 MiB with 256 queued per session (256 MiB per session) | Medium (memory DoS of the server by a user) | Fixed |
| S-3 | Signalling | Unlimited attempts at room codes (30 bits) | Medium (a user could guess open rooms) | Fixed |
| S-4 | TCP server | No header or body timeout and no connection cap (*slowloris*) | Medium (DoS of the TCP port) | Fixed |
| C-1 | E2EE | A malicious server could downgrade the input key from X-Wing to X25519 | Medium (the post-quantum protection of input is lost; the classical one remains) | Fixed |
| C-2 | Signatures | The device challenge has no domain label of its own | Low (separated by format and length; no collision possible today) | Documented and tested; adding the label requires a protocol change |
| H-1 | `/admin` and API | No `Strict-Transport-Security`; the API without anti-framing headers | Low | Fixed |
| I-1 | Identity | The server is the key directory: it can present a fake key the first time | Medium with a malicious server | Mitigated (safety number) |
| P-1 | Media | Rate control collapsed with jitter and random loss; the measured loss tripled the real one | Robustness (not security) | Fixed (§5) |
| P-2 | Server | The UDP self-check created a new QUIC endpoint every 10 minutes and resident memory rose in jumps | Robustness | Fixed (§5) |
| P-3 | Media | At 30 fps and more than ~45 ms of RTT no `Nack` arrived in time and every loss ended in an intra and a freeze | Robustness | Fixed (§5) |

## 1. Threat model

| Actor | What it can do | What it cannot do |
|---|---|---|
| **Honest but curious server** (the operator looks at the database, the log and the traffic going through the relay) | See accounts, friends, open rooms, who enters which room and when, IP addresses, volume, size and timing of the packets the relay forwards | Read anything of the peer connection, not even the media headers: the relay does not terminate QUIC (it forwards the packets encrypted end to end between the peers' identities); read video, audio, voice, input or chat (moreover, SFrame, HPKE and the epoch's chat key, which it never has); know what is typed or played |
| **Malicious** (or compromised) **server** | All of the above; deny service; cut or reorder messages; present a fake identity key on first contact (I-1); impersonate the pairwise key offer: **no** (it is signed); downgrade to X25519: **no longer** (C-1) | Decrypt or forge media, input or chat of a room whose safety numbers were checked; make MLS commits (only the host's, signed, is valid) |
| **Malicious guest** (room member) | See and hear what the host shares while inside; send input if permitted; read the chat while inside and the last 50 messages on entering; write in it (10 every 10 s) and send pictures (8 and 32 MiB a minute, each checked by the host before it is forwarded); try to exhaust resources of the host or of other guests with hostile packets (bounded: M-1) | Read or forge another guest's input (pairwise key); write in the chat under someone else's name (the host sets the author according to the stream it arrives on); keep reading input, media or chat after being kicked (new MLS epoch); make MLS commits |
| **Hostile network** (on the path, without the server) | See addresses, sizes and timings; drop or delay packets | Read or modify anything: QUIC with TLS 1.3 (X25519MLKEM768) end to end between peers (also through the relay), raw keys pinned between peers and the server certificate pinned or validated |
| **Host** | Is trusted for its room: sees and decides everything, and input is injected into its machine; sets the author and time of every chat message and keeps the history (in memory, while the room lasts) | — |

**What each layer protects and what it does not**:

| Layer | Protects | Does not protect |
|---|---|---|
| QUIC/TLS 1.3 (end to end between peers; with the server for signalling) | Confidentiality and integrity against the network and against the relay, which only forwards the packets; post-quantum hybrid X25519MLKEM768 | Sizes and timing of the packets, and who talks to whom (the relay knows it through the binding) |
| MLS (RFC 9420, `openmls`) | Room membership, forward secrecy and post-compromise recovery when someone enters or leaves | MLS control messages go as `PublicMessage` (signed, not encrypted): the server sees who enters and leaves (it already knows through signalling) |
| SFrame (RFC 9605) | Content of video, audio and voice against the server and against whoever forwards without being the sender; replays | Metadata against room members: sizes, timing, track, intra flag |
| HPKE (RFC 9180) with X-Wing | Each guest's input against the other guests and the server; post-quantum | — |
| Chat (MLS exporter per epoch, AES-256-GCM; one random key per picture) | Text, pictures, author and time against the server and the relay; whoever leaves stops reading what is written afterwards; replays; a history or a clear order passing as a message; a picture served under another identifier | Authentication of each member: the key is a group key (see below); size and timing of the messages and of the pictures; nothing against the host |
| Accounts | Only linked devices open signalling and the relay | The server not lying about keys (I-1) |

**The chat and the group key.** The chat goes over each guest's control stream with the host
(star): the guest seals its message for the host, the host opens it, checks that it was sealed by
the MLS leaf of **that** guest, sets the author (guest id and leaf, name from signalling) and the
time, stores it and seals it again for everyone, the author included. The guest only accepts what
the host's leaf seals. As the key is a group key, a seal proves that a member of the epoch made it,
not which one: authorship is guaranteed by the host, which knows through which stream each message
arrived. A guest cannot put a seal into another's stream: each stream goes in the peer connection
between that guest and the host, with TLS end to end also through the relay (which only forwards
its packets and does not have its keys). Before protocol 19, the relay terminated TLS and a guest in
collusion with whoever controlled it could impersonate the host in the chat; that is no longer
possible.

**Pictures in the chat.** A picture is hostile until decoded, whoever sent it. Before sending,
the application writes every picture again (`coroom_codec::picture`): metadata (EXIF with its place
and camera, colour profiles, text blocks) and the hidden colour of erased pixels never leave the
computer. On arrival, the host (for what guests upload) and every guest (for what they fetch) check
that the bytes are the announced size, open with the key of the message and are exactly the kind
and dimensions the message announced. That check walks the whole file, block by block, in code of
our own, and accepts only what the application itself writes: no metadata, no extra blocks, one
plain scan in a JPEG. No decoder sees a file before that, and decoding runs with fixed limits of
memory, pixels and, for animations, pixels a second. A
picture travels sealed with a key of its own (AES-256-GCM, fresh per picture, associated data bound
to its identifier) that exists only inside sealed chat messages: the relay sees size and timing,
and the host, a room member, is the only one that stores it, sealed and in memory, while its
message is among the last 50. An identifier names one picture for as long as the room lives: the
host never takes a second upload under an identifier that was posted, and a guest never lets a
later message change what an identifier means, so no member can put a picture under somebody
else's message. A guest holds at most two unclaimed uploads and three transfers at once, its
allowance follows its identity key (leaving and joining again does not renew it), and what the
host sends it is paced below the video of the whole room; a member who leaves keeps the pictures
it already had, like the text. Dropped or pasted links are never fetched.

**User-installed certificates on Android.** The Android app trusts CA certificates that the user
installs on the phone, also in release builds, on purpose: servers are self-hosted and often signed
by a private CA. Lint's `AcceptsUserCertificates` check is off for this reason (`app/lint.xml`).

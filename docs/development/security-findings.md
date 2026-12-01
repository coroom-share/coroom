# Security findings and fuzzing

Part of the security review of Coroom; the entry point, summary and threat model are in
[`security.md`](security.md). This file holds §3 fuzzing, §4 findings and §5 other (robustness)
findings. The review by layer (§2) is in [`security-review.md`](security-review.md) (§2.1–§2.6),
[`security-review-server.md`](security-review-server.md) (§2.7–§2.9, §2.14) and
[`security-review-code.md`](security-review-code.md) (§2.10–§2.13).

## 3. Fuzzing

`fuzz/` is a separate workspace (`cargo-fuzz` with libFuzzer, nightly) with one target per format
that arrives from the network; the seeds (`fuzz/seeds/`) come from the types and vectors of the
tests (`cargo test -p coroom-session --test fuzz_seeds -- --ignored`), with authentic SFrame packets
and input seals for the targets' fixed keys. Each target checks, besides there being no panics, a
property: exact round trip of each format, bounded memory of the media receiver, slice ranges
without gaps, that what is encrypted decrypts and what is tampered does not, that an MLS error does
not change the epoch, that HTTP routes never give a 5xx with bad input and that signalling leaves no
open rooms when the session closes.

| Target | What it receives | Executions in 60 s (review machine) | Edges covered |
|---|---|---:|---:|
| `proto_media` | Objects header v2 | 63.4 M | 42 |
| `proto_audio` | Audio header | 76.7 M | 18 |
| `proto_input` | `InputPacket` (with `InputState` and its reconciliation), `InputMessage`, datagrams and input stream | 24.6 M | 523 |
| `proto_hid` | HID descriptors of the raw gamepad | 2.4 M | — |
| `proto_control` | Framed control messages, in chunks | 11.0 M | 1,197 |
| `proto_signal` | Signalling messages with the server's maximum | 8.2 M | 759 |
| `proto_api` | API JSON bodies and hexadecimal | 8.8 M | 3,647 |
| `transport_media` | Datagrams, clock and announced interval for reassembly with FEC and `Nack` | 0.66 M (rerun after P-3) | 1,495 |
| `transport_loopback` | Local loopback datagrams | 1.0 M | 160 |
| `crypto_sframe` | SFrame packets with installed keys; encrypt and decrypt | 7.6 M | 208 |
| `crypto_input` | Input seals; seal and open | 2.9 M | 111 |
| `crypto_mls` | `process`, `join` and `add_member` with arbitrary messages | 0.75 M | 6,167 |
| `server_api` | HTTP requests (method, session, route, body) to the real dispatch | 0.47 M | 4,351 |
| `server_signal` | Complete signalling sessions | 0.46 M | 2,632 |
| `server_avatar` | Files uploaded as avatar: limits and stable own PNG | not measured | — |
| `codec_slices` | H.264, HEVC and AV1 packets | 16.5 M | 111 |
| `audio_jitter` | Sequences of audio packets and clock | 2.2 M | 160 |

Result: **no panic or property failure** in 15 minutes of fuzzing on the review machine (60 s per
target, without a sanitizer for lack of disk space). Finding M-1 came from the code review and the
`transport_media` target now checks its bound on every input. CI (`fuzz.yml`, weekly and by hand)
gives each target 120 s with AddressSanitizer and uploads whatever it finds.

## 4. Findings

### M-1 — Unbounded memory in the media receiver (high, fixed)

**Description.** `ReceiverCore::push` created a group's state with `vec![None; object_count]` on
seeing its first datagram, with no limit on open groups (up to 1,024 ahead of the expected one) or
on objects. A malicious peer or relay (the relay sees and can inject datagrams: the media headers go
in the clear) reserved ~1.5 GB per track with 1,024 datagrams of 17 bytes, and the repairs per group
had no cap.
**Fix.** `MAX_OPEN_GROUPS` (64 per track) and `MAX_PENDING_OBJECTS` (131,072 objects in total):
datagrams that exceed them count as invalid; at most as many repairs as source objects per group. A
legitimate sender does not go beyond ~12 open groups at 120 fps.
**Test.** `media::tests::hostile_groups_cannot_reserve_unbounded_memory` and the bounds assertion of
the fuzzing target `transport_media`.

### S-2 — Signalling messages of up to 1 MiB (medium, fixed)

**Description.** The server read signalling with the general maximum of 1 MiB per message, and each
session admits 256 queued messages: an authenticated user could make the server hold 256 MiB for
every recipient session that did not read.
**Fix.** `MAX_SIGNAL_MESSAGE` = 256 KiB (`FrameBuffer::with_max`), validated as soon as the prefix
arrives, without storing the body. The largest thing that travels (the `Welcome` of a room of 32
guests) is 7.5 KB.
**Tests.** `an_oversized_signalling_message_ends_the_session`,
`the_largest_signalling_messages_fit`, `a_smaller_limit_rejects_the_prefix_before_the_body`.

### S-3 — Room codes without an attempt limit (medium, fixed)

**Description.** Codes have 6 characters from 32 symbols (30 bits). Without a limit, a user with
many sessions could try thousands per second; with open rooms, guessing one was a matter of hours.
**Fix.** 10 non-existent codes per minute **per account** (which is not reset by opening another
session; per session in development mode); afterwards, `RoomNotFound` with "wait a minute".
**Test.** `guessing_room_codes_is_rate_limited_per_account`.

### S-4 — *Slowloris* in the TCP stack (medium, fixed)

**Description.** After the TLS handshake, `hyper` served without a timer: no header, body or idle
timeout, and no connection cap; a client that sent the headers byte by byte held connections
indefinitely.
**Fix.** `HEADER_TIMEOUT` (10 s per request), `BODY_TIMEOUT` (20 s, responds 408), HTTP/2 `PING`
every 30 s and `MAX_TCP_CONNECTIONS` (1,024). HTTP/3 already closed idle connections through the
QUIC `idle_timeout`.
**Test.** `apps/server/tests/hardening.rs`: the connection with half-sent headers is closed after
10 s and a normal request still gets an answer.

### C-1 — Downgrade from X-Wing to X25519 (medium, fixed)

**Description.** The guest receives the host's signed X-Wing key through signalling. If the
signature did not verify, it fell back to X25519 "to keep working": a malicious server could
corrupt the key on purpose and obtain an input key without post-quantum protection (store today,
decrypt with a quantum computer tomorrow). The classical one remained intact.
**Fix.** No fallback: with the tampered key, the guest warns ("possible tampering on the server")
and does not establish the input key; the host rejects any offer that is not X-Wing (it always
publishes its own).
**Test.** `remote::wire::tests::a_tampered_host_key_is_refused_without_falling_back_to_x25519`.

### C-2 — Device challenge without a domain label (low, documented)

See [§2.6](security-review.md#26-challenge-signing-and-signature-domains). Tested by
`signature_domains_are_pairwise_disjoint`, `real_signed_messages_fall_in_exactly_one_domain` and
`the_device_challenge_is_its_own_signature_domain`.

### H-1 — HSTS and API headers (low, fixed)

See [§2.8](security-review-server.md#28-administration-admin-and-http-headers). Tests:
`the_admin_page_has_every_security_header_and_no_cookies` and
`errors_have_code_and_spanish_message`.

### I-1 — The server as key directory (medium with a malicious server, mitigated)

See [§2.5](security-review.md#25-identity-binding-in-tls-and-safety-number). No automatic test is
possible (it is a property of the design); the mitigation (safety number visible and remembered) is
covered by the room and settings tests.

## 5. Other findings (robustness)

**P-1 — Rate control and measured loss with jitter.** The network matrix
(`apps/desktop/tests/matrix/main.rs`) found that with the `medium` profile (2 %, 30 ± 10 ms) the bitrate
fell from 1.5 Mbit/s to the minimum (150 kbit/s) and the ladder dropped to 11 fps. Two causes: (1)
the "queue" was the median OWD of each report minus the 10 s minimum, which with ±10 ms of jitter
hovers around the 10 ms threshold with no queue at all; (2) any loss above 2 % cut by 15 % and never
recovered, and the measured loss tripled the real one because originals delayed by jitter that
arrived after the `Nack` counted as lost. Fixes: the queue is now the minimum of the last 500 ms
over the 10 s minimum; loss follows the GCC thresholds (`draft-ietf-rmcat-gcc`): grow below 2 %,
hold up to 10 %, cut `loss/2` above; and what arrives within half an RTT after the `Nack` counts as
arrived. Repeating the matrix revealed a third cause, in `bad` (5 %): the loss of each 50 ms report
(about 10 objects) is noisy, a single object is already 10 %, and with a single estimate any cut due
to queue no longer recovered because with 5 % loss it is not possible to grow. Now, as in GCC, there
are two estimates, by delay and by loss, the target is the minimum and the loss is that of the
reports of the last second. Tests: `random_loss_and_jitter_without_queue_hold_the_bitrate` (random
loss per report and a transient 1 s queue), `the_loss_is_measured_over_a_window_of_reports`,
`heavy_loss_without_queue_cuts_like_gcc`, `jitter_late_originals_after_a_nack_are_not_counted_as_lost`
and the matrix itself.

**P-2 — Resident memory of the UDP self-check.** The long-running test raised resident memory in
jumps of 4-6 MB every 10 minutes, the period of the server's UDP self-check: each check created a
client `quinn::Endpoint` with its receive buffers and the allocator did not give the memory back (80
checks in a row: +27 MB). Now the endpoint is created once per address family and reused (80
checks: +2 MB). Test: `probe::tests::the_probe_reuses_one_client_endpoint_per_family`.

**P-3 — Retransmissions that never arrived in time.** Also from the matrix: gaps of 400-770 ms in
`medium` and `bad` without the bitrate explaining them. Three chained causes: (1) the guest assumed
60 fps for the reassembly deadlines (it did not know the host's) and at 30 fps the maximum deadline
after a `Nack` was 67 ms, so with more than ~45 ms of RTT no retransmission arrived and every lost
object without enough FEC ended in an intra; (2) even if the RTT did not fit in 4 intervals,
discarding a video frame always turns out worse than waiting for its retransmission, because the
intra that is requested also takes an RTT and is the largest frame (and the one most often lost);
(3) when a held frame completed, those behind it arrived all at once at a queue of 2 towards the
decoder that discarded the oldest, broke the reference chain and requested another intra. Fixes:
`MediaReceiver::set_track_interval` with the fps from `CodecSelected` (clamped to 15-240 fps); for
video, maximum deadline `max(4 intervals, 3 RTT + 1 interval)` with 400 ms at most; a queue of 16
compressed frames towards the decoder (no added latency while the decoder keeps up: what is
discarded is what was already decoded, as only the last one is presented); and when an intra
arrives the guest can request another without waiting 250 ms. Result: from 3-8 groups discarded per
10 s session in `medium` and `bad` to 0-1. Tests:
`video_waits_for_the_retransmission_when_the_rtt_is_long`, `announced_track_intervals_are_clamped`
and the matrix.

# coroom desktop: remote session tests

## overview

`apps/desktop/tests/remote/` runs the remote session end to end in process: a real server
(`coroom-server`, ephemeral ports, self-signed certificate, temporary SQLite and **accounts**: each
end is a user with a linked identity, see `tests/common`), a host with a 640×360 synthetic source at
30 fps and a headless guest (null presentation), all on `127.0.0.1`. One file per scenario group;
`main.rs` holds the shared helpers (start host and guest, wait with a deadline, room code, finish).

| Scenario | File | What it proves |
|---|---|---|
| (a) direct | `delivery.rs` | 150 frames, ≥ 98 % presented, the eight stages measured, both ends agree on the safety number, fingerprints and input key, and the HPKE pairwise secret matches |
| (b) `force_relay` | `delivery.rs` | the same through the server relay; a room mixes a direct and a relayed guest, each on its path |
| (c) lossy links | `freezes.rs` | with `tc netem` on `lo` (skipped without it) and always with an in-process `UdpLossy` proxy (2 %, 10 ± 5 ms): no gap over 100 ms between presentations; with loss the video waits for the retransmission |
| (d) kick | `encryption.rs` | the kicked guest stops presenting and cannot decrypt the new epoch |
| (e) SFrame A/B | `encryption.rs` | debug only: two rooms at once, with and without SFrame, short rounds; total p50 difference < 0.5 ms in the best round |
| (f) codec negotiation | `codecs.rs` | the host encodes AV1 (SVT-AV1) and H.264 (OpenH264); an H.264-only guest gets H.264, an AV1 guest (dav1d) gets AV1, and an H.264-only guest joining a running AV1 room moves the room to H.264 |
| (g) cursor | `cursor.rs` | each frame arrives with the host's real cursor shape and position |
| (h, o) accounts | `accounts.rs` | the host sees the guest's user and name, invites through the signaling (`SessionEvent::Invited`), the guest sees the host's name; inviting a non-friend warns; every guest learns who is in the room |
| (i) development mode | `accounts.rs` | `COROOM_DEV_TOKEN` still works without accounts |
| (j) reconnect | `reconnect.rs` | a guest that loses the link reports `Reconnecting`, rejoins with `Reconnected` and keeps presenting; before the video it measures the link quality (`QualityEstimate`) |
| (k) still screen | `still_screen.rs` | two guests in a row see the image although capture delivers no more frames, and almost nothing is encoded |
| (l) shallow queue | `reconnect.rs` | a link with a small queue (2 Mbit/s, 15 ms) loses intra bursts and the video recovers without an intra storm |
| (m) live changes | `source_change.rs` | with the room open the host changes source (another size), codec and bitrate cap and the guest keeps presenting |
| (n) outages | `outages.rs` | 600 ms outages every 3 s with 1 % loss and 10 Mbit/s: the video returns at most 500 ms after each |
| (p) resolution and fps | `resolution.rs` | the host lowers the resolution cap and fps (then raises them) and the guest keeps presenting at the new size and cadence; an odd cap is rounded |
| (q) no sharing | `sharing.rs` | a voice and chat room: a guest joins without video and knows nobody shares; the host starts sharing with the room open and the video arrives; after it stops nothing is sent again, not even the last frame when a new guest asks for an intra |
| (r) handover | `handover.rs` | A offers the room to B, B opens its own (voice only) and answers with the code, A sends everyone there (B too, as confirmation, and D, who joins A's room meanwhile) and waits for them to leave; then A joins too; A and C end in B's room |
| (s) game audio | `game_audio.rs` | a voice-only room opens the game capture but sends nothing; sharing sends it and stopping stops it |
| (s) policed link | `policed.rs` | a 2 Mbit/s policer (15 ms queue, no random loss) and a noisy image that asks for more: within 5 s rate control settles (start-up probe and burst ceiling) and from then on no frame is lost and the target does not saw-tooth; it fails if the final target exceeds the link or the video stops |
| (t) video off | `video_off.rs`, `video_off_room.rs`, `video_back.rs` | a guest with its video off keeps hearing the game and gets no video, does not hold back the others (its link does not count for the rate), nothing is encoded with nobody watching, and turning it on brings an intra at once with no loss reported |

Scenarios (a)–(e) use OpenH264 on both ends so their timing bounds stay comparable. Under
`cargo test` they run one at a time (a shared lock), since the A/B measures tenths of a millisecond;
under nextest each test is its own process and its `.config/nextest.toml` group allows two at once.
Timing bounds (gaps, delivered ratios at real rate, cadences, p50) use `timing_assert!` and only
warn; what proves the function (frames presented, codec, path, keys) uses `assert!`.

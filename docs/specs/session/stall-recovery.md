# coroom-session: the stall after a lost group

When a video group is lost the guest drops frames until the next keyframe (`loopback::decode`). The
stall the user sees is that wait. Budget: well under 500 ms at RTT 5 ms.

## Where the time goes

Measured with `apps/desktop/tests/stall_recovery.rs` and the debug lines below (5 % loss,
2.5 ± 0.5 ms each way, 60 fps, 1280×720 OpenH264 at 8 Mbit/s, 100 ms cuts every 300 ms):

| Step | Log line (target) | Typical |
|---|---|---|
| Detection: the group expires (NACK deadline, at most 4 intervals) | — | ≤ 67 ms after the first loss |
| Request reaches the host (stream and datagram copy) | `keyframe request sent` (`coroom_transport::media::receiver::io`, debug) → `keyframe request` with the gate decision (`coroom_session::remote::host::keyframe`, debug) | ~RTT/2; longer when the request itself falls in the cut |
| Host reaction: next capture, encode, pacing the keyframe out | `keyframe sent` with group and bytes (`coroom_session::remote::host::send`, debug) | ~40 ms (33 KB keyframe) |
| Delivery and decode | `video decodable again after waiting for a keyframe` with waited ms and dropped frames (`coroom_session::loopback::decode::step`, info) | ~5 ms |

Guest waits for a keyframe were 24–48 ms on average, 95 ms at most (a second loss 46 ms after a
keyframe, deferred by the gate by design). Most 100 ms cuts need no keyframe at all: NACK repairs
them and the stall is the cut plus ~40 ms.

## What was wrong

`KeyframeGate` treated any two forced keyframes less than 1 s apart as a keyframe storm and
doubled the wait each time, up to 16 × (RTT + 2 intervals + 10 ms): 770 ms at RTT 5 ms and 60 fps.
Independent losses a few hundred ms apart (a lossy relayed path) climbed to that cap, matching the
field guest that dropped up to 51 frames (~850 ms) waiting for a keyframe. A storm is now only a
request that comes less than two current waits after the last keyframe left (see
`remote::host::gate`).

## Tests

- `remote::host::tests`: independent losses get a keyframe at once; a loss right after each
  keyframe still backs off.
- `apps/desktop/tests/stall_recovery.rs` `video_recovers_quickly_after_each_lost_group`: a session
  through `UdpLossy` (5 % loss, 2.5 ± 0.5 ms), 20 cuts of 100 ms every 300 ms made with
  `UdpLossy::set_cut` once video flows. Functional: the video went through the proxy and frames
  are presented again after the last cut. Timing: at least four seconds of frames presented and
  no stall longer than the cut plus 200 ms.

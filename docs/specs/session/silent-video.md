# coroom-session: a video track that goes silent

The session can be alive (audio, input and control flow) while no video arrives. Two things make
that happen and each has its own answer.

## Host: a stalled link must not stay stalled

`send_loop` skips a guest whose link is stalled (`MediaSender::stalled`, see
`docs/specs/transport/media-2.md`) and asks for a keyframe, so the first frame that leaves when
the link clears is one. The path-queue half of that verdict is measured from video groups only.
Once the link was skipped nothing measured it again, so one report over `STALE_QUEUE` (a delay
spike of a few hundred milliseconds) kept the guest without video for the rest of the session
while audio went on. The measurement now ages (`RateController::queue_delay_at`): the link is
tried again once the measured queue has had time to drain, and the frame that leaves measures it
again.

`send_loop` logs `video output stopped: every guest link is stalled` (warn, with the group, the
number of links and the send queue in ms) when it first skips a frame for every guest, and
`video output resumed` (info, with how long it was held) on the first frame that leaves after
that.

## Guest: `remote::guest::silent_video`

`SilentVideo` watches the arrival of video frames in `media_loop` (`guest/media/silent.rs` acts on
it). It is polled on the 100 ms
watch tick and only counts while the guest watches: codec known, video not paused, the host
sharing something (`Core::host_sharing`, from `ControlMessage::Sharing`). It does nothing before
the first frame of a connection (`VideoWatch` covers the start).

- `SILENCE` (200 ms): a track with no frame for this long is probed with a `KeyframeRequest`.
- Each probe doubles the wait up to `MAX_WAIT` (3.2 s). With no answer the probes go out 0.2,
  0.6, 1.4, 3.0, 6.2 s after the last frame and then every 3.2 s.
- The third unanswered probe also renegotiates the track (`Probe::Renegotiate`): the receiver
  forgets the video groups it holds (`MediaReceiver::resync`) and the guest announces its
  capabilities again, which makes the host select the codec again.
- `stalled()`: the first probe went unanswered (0.6 s of silence). `media_loop` then emits
  `SessionEvent::VideoStalled(true)` and logs `video stalled: no video frame arrives while the
  session is alive` (warn, with the silence in ms, the probe and the datagrams received, which
  keep growing when only video is missing). The first frame that arrives logs `video resumed`
  (info, with the silence, the group and whether it is a keyframe) and emits
  `VideoStalled(false)`; so does pausing the video, the host no longer sharing, and the end of
  the connection.
- A still screen is silent too: the host only sends a frame when the capture delivers one. Its
  probes are answered (the host repeats the last frame as a keyframe), so no stall is reported,
  and the wait keeps its doubled value: a still screen costs one keyframe every 3.2 s at most.
  Two frames less than `SILENCE` apart (the picture moves again) restore the 200 ms wait.

The watchdog does not reconnect: a path with no datagrams at all is `MediaWatchdog`'s.

## Tests

- `remote::guest::silent_video::tests`: nothing asked before the first frame or while not watching; a
  flowing track is never probed; the probe times, the renegotiation and `stalled()` of a silent
  track; answered probes space out and never report a stall; motion restores the short wait.
- `apps/desktop/tests/video_stall.rs`
  `video_returns_within_half_a_second_after_a_delay_spike`: a session through `UdpLossy`, then
  400 ms of extra delay for 1.5 s. A frame captured after the spike must be presented and video
  must keep flowing (it never returned before the measurement aged). Timing: back within 500 ms.

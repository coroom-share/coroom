# coroom-capture: pipewire::capturing

## pipewire::capturing

`impl Capturer for PipeWireCapturer`:
- `start_may_wait_for_user`: true (the portal may show its dialog at start).
- `targets`: one `Monitor { id: 0, name: TARGET_NAME }`.
- `start`: stops, spawns the portal (adopting the token outcome even on failure; keeps the new input token), then the `pipewire` thread; waits for its `ready`; on error stops and returns it. Thread creation failure stops the portal.
- `next_frame` / `next_frame_timeout`: from the mailbox; "the capture has not started" if not running; "the capture ended" when the mailbox closes; the timeout variant runs the first-frame watchdog when no frame arrives.
- `take_cursor`: latest cursor update.
- `stop`: quit stream thread, join, stop portal, join.
- `set_gpu_frames`: with `GpuFrames::DmaBuf` and some modifier, the next capture offers DMA-BUF before shared memory (`COROOM_ZERO_COPY=0` prevents it). While running in DMA-BUF, `Off` switches to shared memory now: the stream renegotiates with the compositor without cutting (the negotiated encoder does not import DMA-BUF). Switching back to DMA-BUF in flight does not happen: it waits for the next capture.
- `set_options`: cadence proposed to the compositor and, with `hdr`, `RGBA_F16` before the 8-bit formats (if the compositor does not offer it, capture stays SDR). SPA does not carry the transfer function yet: `RGBA_F16` is interpreted as linear scRGB (1.0 = 80 nits), the floating-point convention of KWin and Windows. While running the cadence changes at once (among the frames the compositor delivers); HDR and size apply to the next capture.

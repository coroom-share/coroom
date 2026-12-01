# coroom-proto: video

## video

Video geometry: stream size from the captured size and the resolution cap.

The cap (`EncoderConfig.width × height` in `coroom-codec`, "maximum resolution" in settings) is a
**maximum**, not a fixed size: anything captured larger is reduced to fit, keeping its aspect ratio;
anything that already fits is left as is. Used by captures that choose their own size (synthetic),
by the encoder (GPU or CPU) and by the session when announcing the stream size (`HostFrameSize`,
`CodecSelected`), so it lives here where all of them can reach it.

- `fit(captured, max) -> (u32, u32)`: `captured` reduced to `max` if it does not fit, keeping the
  aspect ratio, with even sides (required by 4:2:0 codecs); never enlarged, never below 2 × 2. Zero
  input sides count as 1; something that already fits is returned untouched even with odd sides.
  The side that overflows most drives the scale; the other side is scaled with integer arithmetic
  (no floating point).

# coroom-audio: codec

## codec

Opus (RFC 6716) with libopus **1.6.1** through the crate `opusic-c`.

Crate choice (checked on crates.io in October 2026):

- `opusic-c` 1.6.1 / `opusic-sys` 0.7.5 (BSD-3-Clause, published August 2026): bundles libopus
  1.6.1 with the DRED weights inside the source and builds it with CMake; the bindings are
  pre-generated (no `bindgen` nor libclang) and it builds with MSVC without system dependencies.
  It exposes in-band FEC, DTX, `OPUS_SET_DRED_DURATION` and the DRED decoder (`opusic_c::dred`,
  feature `dred`).
- `opus-codec` 0.2.0 (libopus 1.5.2): its `dred` feature **downloads** the model at build time
  with `sh`, `tar` and `wget`/`curl` (does not work on Windows) and needs `bindgen`. Rejected.

Profiles:

- `Profile::Game`: stereo, `OPUS_APPLICATION_RESTRICTED_LOWDELAY` (CELT only, 2.5 ms lookahead),
  128 kbit/s by default (128-160), constrained VBR, signal `Music`. No in-band FEC (LBRR is SILK only) and no DRED (a speech
  vocoder): losses are covered by whole copies of earlier packets sent after them, sized by the
  host to the measured loss (`coroom_session` `remote::audio::redundancy`), and concealed with
  PLC when no copy arrives.
- `Profile::Voice`: mono, `OPUS_APPLICATION_VOIP`, 32 kbit/s by default (32-48), signal `Voice`,
  DTX, in-band FEC (SILK LBRR, mode 1, with an expected loss of 10 %) and, on Linux, **DRED**
  with 100 ms of redundancy. On Windows, classic FEC (`dred_available()` is `false`).

Both encoders use complexity 9 and constrained VBR. No allocation on the hot path:
`OpusEncoder::encode` writes into the caller's buffer and `OpusDecoder::decode` into the caller's
output frame. Codec errors become `AudioError::Codec("{what}: {code:?}")`.

| Item | Value / behaviour |
|---|---|
| `MAX_PACKET` | 1275: max bytes of an Opus packet of one frame (RFC 6716 §3.4) |
| `DRED_FRAMES` | 10: 10 ms frames of DRED redundancy the voice profile asks for (100 ms) |
| `VOICE_EXPECTED_LOSS` | 10: loss (%) told to the voice encoder to size in-band FEC |

- `libopus_version()`: the linked libopus version without the `libopus ` prefix.
- `dred_available()`: whether this binary decodes DRED (Linux; Windows uses classic FEC).
- `packet_samples(packet)`: samples per channel of an Opus packet at 48 kHz (480 for 10 ms, 960
  for 20 ms), `None` if invalid.
- `is_silk_or_hybrid(packet)`: whether the packet is SILK or hybrid (the only modes with in-band
  FEC), from its TOC byte (config < 16).
- `is_dtx_packet(len)`: whether the encoder emitted a DTX frame (1 or 2 bytes: no need to send it).
- `Profile`: `Game`, `Voice`. `format()` (`AudioFormat::GAME` / `VOICE`), `default_bitrate()`
  (128 000 / 32 000 bit/s), `bitrate_range()` ((128 000, 160 000) / (32 000, 48 000)).
- `Recovery`: how a lost frame was rebuilt: `Fec` (in-band FEC of the next packet), `Dred` (deep
  redundancy of the next packet), `Plc` (concealment without data).

## codec::encoder

`OpusEncoder`: Opus encoder of a profile (`Debug` shows profile, bitrate and DRED).

- `new(profile)`: encoder with the profile settings above and its default bitrate. DRED is asked
  for only when `dred_available()`; if libopus refuses it the encoder works without it.
- `profile()`, `bitrate()`, `fec()` (the profile carries in-band FEC: voice), `dred()` (the
  encoder embeds DRED).
- `set_bitrate(bps) -> Result<u32>`: sets the bitrate clamped to the profile range; returns the
  applied value.
- `set_expected_loss(percent)`: expected loss in % (FEC and DRED are sized with it), at most 100.
- `lookahead()`: samples per channel the encoder looks ahead (its algorithmic delay).
- `encode(pcm, out) -> Result<usize>`: encodes 10 or 20 ms of interleaved `pcm` into `out`;
  returns the packet bytes (1 or 2 for a DTX frame, which need not be sent). Any other length is
  `BufferTooSmall { needed: one frame, available }`.

## codec::decoder

`OpusDecoder`: Opus decoder of a profile, one per sender (`Debug` shows the frame size).

- `new(profile)`: decoder (with DRED for the voice profile on Linux, see `platform::dred`).
- `decode_frames(packet, frames, out)`: decodes a 10 or 20 ms packet (`frames` = 1 or 2, clamped)
  into `out`; with `None`, conceals `frames` frames. Returns interleaved samples written.
  `BufferTooSmall` if `out` is shorter than the frames.
- `decode(packet, out)`: one 10 ms frame; with `None`, concealment (PLC).
- `recover(next, next_fec, next_dred, out) -> Result<Recovery>`: rebuilds the lost frame right
  before `next` (the following packet, if it arrived and is not empty): with its in-band FEC if
  `next_fec` and it is SILK or hybrid; with its DRED if `next_dred` and this binary decodes it;
  otherwise with PLC. Writes one frame to `out`.

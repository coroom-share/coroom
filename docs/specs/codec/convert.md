# coroom-codec: convert, convert::sdr, convert::hdr, convert::pq, convert::band, convert::repack

## convert

CPU colour conversion.

- **SDR** uses the `yuv` crate (SIMD: AVX2/SSE4.1 on x86-64, NEON on aarch64): BGRA → I420 (software
  encoders), BGRA → NV12 (hardware encoder input), BGRA → I444 / NV24 (4:4:4).
- **Matrix: BT.709, limited range** (Y ∈ [16, 235], U and V ∈ [16, 240]); it is what the encoders signal in
  the VUI. The `coroom-render` WGSL shader inverts it with the coefficients of `crate::color::Matrix`.
- **HDR** (own code, no SIMD): BGRA (sRGB; SDR placed at the BT.2408 reference white of 203 nits) or
  half-float RGBA (linear scRGB, 1.0 = 80 nits) → BT.2020 with PQ, 10 bits, limited range, written as P010
  (hardware) or three 10-bit planes (SVT-AV1); and the reverse direction, half-float RGBA → SDR BGRA with
  the tone mapping of `crate::color::tone_map` when the capture is HDR and the stream is not.

| Item | Meaning |
|---|---|
| `MATRIX` | `YuvStandardMatrix::Bt709`, the SDR conversion matrix. |
| `RANGE` | `YuvRange::Limited`. |
| `check_bgra` / `check_rgba16f` (private) | Reject a wrong pixel format ("expected BGRA but got …"), an empty frame, a stride shorter than one row or a buffer shorter than `stride·(h−1)+row` (`CodecError::Unsupported`). |

## convert::sdr

All functions validate the input as BGRA first; `yuv` errors become `CodecError::Backend("BGRA → <fmt> conversion: …")`.
Conversion mode `YuvConversionMode::Balanced`.

| Function | Description |
|---|---|
| `bgra_to_i420(frame)` | New compact I420 frame (stride = width, SDR colour). |
| `bgra_to_i420_into(frame, out)` | Same, writing compact Y, U, V into `out`, reused between frames to avoid one allocation per frame. |
| `bgra_to_i420_planes(frame, [(y, stride); 3])` | Into three foreign planes (e.g. an `AVFrame`'s), each with its own row stride in bytes. |
| `bgra_to_nv12_planes(frame, [(y, s), (uv, s)])` | Into the Y and UV planes of a foreign NV12 (hardware encoder input). |
| `bgra_to_i444(frame)` | New compact I444 frame. |
| `bgra_to_i444_planes(frame, planes)` | Into three foreign I444 planes (e.g. an `AVFrame` `yuv444p`). |
| `bgra_to_nv24_planes(frame, planes)` | Into the Y and UV planes of a foreign NV24 (the 4:4:4 input of Vulkan Video). |

## convert::hdr

| Item | Description |
|---|---|
| `TenBitPlanes::P010 { y, uv }` | Destination for hardware encoders: Y plus interleaved UV, 16-bit little-endian words with the 10 bits in the high part. Each plane is `(bytes, row stride in bytes)`. |
| `TenBitPlanes::Planar { y, u, v }` | `yuv420p10le` (SVT-AV1): three planes of 16-bit little-endian words with the 10 bits in the low part. |
| `to_hdr10_planes(frame, out)` | BGRA (SDR) or `Rgba16F` (scRGB) → BT.2020 PQ, 10 bits, 4:2:0, limited range (HDR10). Other formats: `Unsupported("the HDR conversion expects BGRA or floating-point RGBA, not …")`; planes too small for the size: `Unsupported("10-bit planes too small")`. Rows are split in bands across up to 8 threads (`available_parallelism`), using scoped threads. |
| `to_p010(frame)` | Compact P010 frame (BT.2020 PQ), colour `ColorSpace::HDR10`. |
| `rgba16f_to_bgra(frame)` | `Rgba16F` (linear scRGB, HDR) → SDR BGRA: the reference white (203 nits) maps to white, highlights are compressed with `tone_map`, encoded with the sRGB curve. Used by the session when the capture is HDR and the stream is not. |

## convert::pq

- `PqTable`: inverse-PQ lookup indexed by the bits of the `f32` of `nits / 10 000`: 128 segments per
  octave over `PQ_TABLE_OCTAVES` = 32 octaves below 1 (from 2⁻³²·10 000 nits ≈ 2·10⁻⁶ nits up to 10 000
  nits), with linear interpolation. No roots or powers per channel (integer ops and one read); error stays
  far below one 10-bit code (test: under 0.1 code).
  - `PQ_TABLE_STEP_SHIFT` = 23 − 7: mantissa bits that pick the segment inside the octave.
  - `PQ_TABLE_MIN_BITS`: the `f32` bits of the smallest table value (2⁻³²).
  - `encode(nits)`: PQ signal; negatives and NaN count as black (`max` discards NaN, `clamp` would turn
    it into white). Below the table, a straight line to the first value (PQ(0) is practically 0).
- `f16_table`: half-float → `f32` lookup (256 KiB), saves per-channel decoding.
- `srgb_table`: 8-bit sRGB → linear lookup.
- `hdr_row(frame, row, out)`: BT.2020 PQ R′G′B′ of one row of an already validated BGRA or half-float
  frame (`width` pixels).

## convert::band

- `Band`: slice of the destination planes for some chroma rows (and twice as many luma rows).
- `ycbcr10(matrix, rgb)`: 10-bit limited-range Y′CbCr: `64 + 876·Y`, `512 + 896·Cb`, `512 + 896·Cr`.
- `code10(value)`: rounded 10-bit code via `+ 0.5` and truncation (`f32::round` is a libm call without
  SSE4.1, and this runs per pixel).
- `hdr_band(frame, band, strides, first, rows)`: converts chroma rows `first..first+rows` and their luma
  rows; chroma is the mean R′G′B′ of each 2×2 block (odd edges repeated). P010 shifts codes left by 6.

## convert::repack

| Function | Description |
|---|---|
| `planar10_to_p010((w, h), [(plane, stride); 3])` | `yuv420p10le` (10 bits in the low part, strides in bytes) → compact P010. What 10-bit software decoders deliver. Short planes: `Backend("incomplete 10-bit planes")`. |
| `i420_to_nv12_planes(frame, planes)` | Copies an I420 frame into a foreign NV12, interleaving U and V. Not I420: `Unsupported("expected I420 but got …")`; planes too small: `Unsupported("NV12 planes too small")`. |

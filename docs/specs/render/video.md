# coroom-render: video, video::params, video::planes, video::upload, yuv.wgsl

## video
- Shared GPU pipeline of `layer::VideoLayer` (video inside the UI) and `offscreen::OffscreenPresenter`: frame
  textures (three `R8Unorm` for I420/I444, `R8Unorm` + `Rg8Unorm` for NV12, `R16Unorm` + `Rg16Unorm` for P010),
  `Rgba8Unorm` cursor texture, a triangle covering the pass viewport and `yuv.wgsl`, which crops to the video rect
  and converts with the frame's matrix and transfer (`color`).
- P010 needs `TEXTURE_FORMAT_16BIT_NORM` (desktop Vulkan and D3D12 have it; the device requests it if present).
  Without it the 10 bits are reduced to 8 on the CPU (NV12, high byte) with a single warning on stderr: precision
  is lost, not HDR.
- Also draws an imported NV12 texture (the decoder's Vulkan image, `show_imported`) with views of its two planes
  and a crop of the visible part (the decoder aligns the image size).
- `CURSOR_SIDE = 8.0`: fallback (white square) cursor side in target pixels until the real shape arrives.
- `video_rect(frame, target) -> [x, y, w, h]` (public, re-exported at crate root): largest centred rect in target
  pixels fitting the frame without distortion (black bars on the sides or top/bottom).
- `VideoPipeline` (crate-private): `new(device, queue, target_format)`, `set_output` (SDR or HDR with headroom),
  `upload(device, queue, frame)`, `show_imported`, `set_cursor_image` (only re-uploads when the shape id or Arc
  changes; invalid images fall back to the square), `update_params(queue, area, cursor)` (area `[x, y, w, h]` in
  physical pixels of the whole target, since the fragment `@builtin(position)` is), `frame_size()` (`(0, 0)` until
  a frame), `draw(pass)` (nothing until a frame). 1×1 blank textures fill unused slots (R8 = 128, RG8 = 128,128,
  RGBA = 0).

## video::params
- `Params` uniform (std140, 8 × vec4): `video_rect` (origin, size in target pixels); `cursor` (fallback square:
  centre x, y, half side, visibility); `cursor_rect` (shaped cursor origin and size in target pixels); `mode` (x: 1
  if semiplanar NV12/P010; y: 0 no cursor, 1 square, 2 shaped; z, w: visible part of the texture, 1 except for
  imported images, which may be larger); `yuv_r`, `yuv_g`, `yuv_b` (affine Y′CbCr → R′G′B′ matrix rows from
  `color::yuv_to_rgb`); `color` (x: 1 with PQ; y: 1 with HDR output, extended sRGB; z: display headroom; w unused).
- Depth: P010 uses 10 bits with normalised-sample scale `65535 / 64`; others 8 bits, scale 255 (GPU plane layout =
  image layout).

## video::planes
- `Planes { layout, width, height, y, u, v }`: `u` is U (I420, I444) or interleaved UV (NV12, P010); `v` only for
  I420 and I444. Textures are created with each plane's size in texels.
- `plane_fits(len, stride, row_bytes, rows)`: `rows > 0`, `stride ≥ row_bytes` and
  `len ≥ stride × (rows − 1) + row_bytes`. `planar_fits` applies it to every plane of a `PlanarImage`.
- `p010_to_nv12`: keeps the high byte of each 16-bit word, for devices without 16-bit textures.

## video::upload
- Validates plane sizes per format; incoherent planes → `RenderError::Unsupported("<layout> planes inconsistent
  with W×H")`; `Vulkan`/`Gpu` images → `Unsupported` (this presenter does not import GPU images; the window
  presenter with the shared Vulkan device is needed). Recreates textures when size or layout changes, rebuilds the
  bind group when textures change or after an imported frame.

## yuv.wgsl
- Y′CbCr → RGB conversion for decoded video (planar I420/I444 in three planes; semiplanar NV12/P010 in two), with
  black bars and the local cursor: real shape (RGBA texture with hotspot) or, until it arrives, a white square.
- Matrix: the affine one from `color::yuv_to_rgb` (BT.709 limited range as `coroom_codec::convert`, or BT.2020 at
  10 bits), with range and depth folded in.
- Transfer: SDR as is (clamped); PQ (HDR10, SMPTE ST 2084 EOTF) → nits → BT.709 linear relative to 203-nit white
  (BT.2020 → BT.709 matrix columns from `color::BT2020_TO_BT709`) → soft clip to display headroom and extended
  sRGB on an HDR output, or tone mapping (knee at 0.9 of peak and Reinhard shoulder on max(RGB),
  `color::tone_map_peak`) and sRGB on SDR. Same maths in Rust in `color::output`.
- Output is in gamma space (like captured BGRA): the presenter writes to a view without sRGB suffix so it is not
  encoded twice (in HDR, `hdr` converts it to linear).
- Bindings: 0 `tex_y`, 1 `tex_u`, 2 `tex_v`, 3 sampler, 4 `Params` uniform, 5 `tex_uv` (semiplanar chroma),
  6 `tex_cursor`. Vertex stage: one full-screen triangle without a vertex buffer.
- Fragment: fallback square cursor (mode.y = 1) is drawn first in white; outside `video_rect` black bars keep the
  aspect ratio; texture coordinates scaled by the crop (`mode.zw` when > 0); shaped cursor (mode.y = 2) blended as
  non-premultiplied RGBA in gamma space like the video.

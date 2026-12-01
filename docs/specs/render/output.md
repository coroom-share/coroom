# coroom-render: overlay, layer, color, hdr, offscreen

## overlay

The interface on top of the video: a premultiplied-alpha texture drawn over the target. The window compositor
first draws the background and the video layers and, last, the texture where `iced` left the interface (cleared to
transparent before drawing, so its contents are already premultiplied by alpha). `OverlayBlit` copies it on top
with the `(1, 1 − α)` blend (`PREMULTIPLIED_ALPHA_BLENDING`) using one triangle that covers the whole target; both
textures have the same size and are read per pixel (`textureLoad`), without a sampler.

- `OverlayBlit::new(device, format)`: pass towards targets of `format` (the interface texture's format).
- `bind(device, source) -> BindGroup`: binding to the texture to draw on top (one per texture; reuse it while the
  texture does not change).
- `draw(pass, bind_group)`: draws the bound texture over the pass (same size as the texture), 3 vertices.
- `Debug` is non-exhaustive. Labels: `coroom-overlay`.

## layer

Video as a layer of a render pass. `VideoLayer` lives in the window compositor (one per video source; the pass
composes the video and, above it, the interface texture) or, without a compositor, inside the `Pipeline` of the
interface's video widget (`iced_wgpu`), always with the same `wgpu::Device` and queue as the interface. Before the
pass it uploads the frame planes (I420 or NV12, one CPU-to-GPU copy) or imports the decoder's Vulkan image without
a copy (`crate::wgpu::VideoImporter`); in the pass it draws the fitted video and the host cursor inside the
rectangle it was given (`place`, `draw`).

- `VideoLayer::new(device, queue, format)`: layer drawing into views of `format`; with `crate::hdr::HDR_FORMAT`
  the output is HDR in extended sRGB, otherwise SDR with HDR tone mapping.
- `upload(device, queue, importer, frame)`: uploads or imports `frame` if new (skips a repeated `frame_id`). A
  Vulkan image needs the shared device's `importer` and leaves its semaphore signal for the queue's next submit:
  draw and submit in the same interface frame. Error without importer:
  `RenderError::Unsupported("the window does not share its Vulkan device with the decoder")`. CPU copies: 0 when
  importing, 1 when uploading planes.
- `set_output(OutputMode)`: SDR, or HDR with the screen headroom (`crate::hdr::headroom`).
- `set_cursor(device, queue, cursor, image)`: host cursor (position in frame pixels and shape; `None` shape = the
  fallback square).
- `place(queue, [x, y, width, height])`: places the video in that area, in physical pixels of the target.
- `draw(pass)`: draws in the pass (viewport on the `place` area).
- `frame_size()`: size of the shown frame, `None` until there is one. `last_frame()`: last shown frame id.
  `cpu_copies()`: CPU copies of the last frame (1 uploading planes, 0 importing).

## color

Colour space of the video at presentation time and the maths of the `yuv.wgsl` shader, in Rust so it can be
tested. `coroom-render` does not depend on `coroom-codec` (`docs/development/architecture.md` §5): `ColorInfo` is its own copy
of the colour space negotiated in `CodecSelected`, and these functions repeat those in `coroom_codec::color` (both
crates have the same known-value tests).

- **SDR** (BT.709, limited range): Y′CbCr → R′G′B′ with the stream matrix; output stays in gamma space.
- **HDR10** (BT.2020 with PQ): Y′CbCr → R′G′B′ PQ → linear light in nits (`pq_to_nits`) → BT.709 primaries
  (`BT2020_TO_BT709`) relative to the 203-nit reference white. On an HDR surface (`OutputMode::Hdr`) it is
  soft-clipped to the screen headroom and encoded as extended sRGB (values above 1 are brighter than SDR white;
  `crate::hdr` converts to the linear surface). On an SDR surface `tone_map` is applied (identity up to the knee,
  Reinhard shoulder on max(RGB)) and encoded as sRGB.

| Item | Meaning |
|---|---|
| `ColorMatrix::{Bt709 (default), Bt2020}` | YCbCr matrix. BT.709: Kr 0.2126, Kb 0.0722. BT.2020 non-constant luminance: Kr 0.2627, Kb 0.0593. `coefficients() -> (Kr, Kb)`. |
| `ColorInfo { matrix, full_range, pq }` | Colour space of a presented frame; `full_range` false = limited; `pq` true = HDR10 transfer. |
| `ColorInfo::SDR` (default) | BT.709 limited, SDR. |
| `ColorInfo::HDR10` | BT.2020 limited with PQ. |
| `OutputMode::Sdr` | SDR target: HDR converted with `tone_map`. |
| `OutputMode::Hdr { headroom }` | HDR target in extended sRGB (`crate::hdr::HdrOutput`): 1.0 is SDR white and highlights reach `headroom` (screen peak in multiples of SDR white; 1.0 if unknown). |
| `SDR_WHITE_NITS = 203.0` | SDR reference white in an HDR stream (BT.2408). |
| `TONE_KNEE = 0.9` | Knee of `tone_map`. |
| `BT2020_TO_BT709` | BT.2020 → BT.709 primaries in linear light, row-major. |
| `yuv_to_rgb(color, bits, scale) -> [[f32; 4]; 3]` | Affine 3 × 4 row-major matrix the shader applies to `(y, u, v, 1)` sampled from the textures to get R′G′B′; includes range (limited/full) and bit depth. `scale` maps the normalised sample to the integer code (255 for 8 bits; 65535 / 64 for P010, which stores 10 bits in the high part of 16). Internally Y′ = ay·s + cy and C = ac·s + cc, with s the normalised sample. |
| `apply(m, [y, u, v])` | Applies the `yuv_to_rgb` matrix to one sample. |
| `pq_to_nits(signal)` | PQ EOTF (SMPTE ST 2084 constants m1, m2, c1, c2, c3): signal in [0, 1] → nits. |
| `linear_to_srgb(v)` | Linear → sRGB keeping the sign and without clipping (extended sRGB). |
| `srgb_to_linear(v)` | sRGB → linear keeping the sign (what the final pass of `crate::hdr` does). |
| `tone_map(rgb)` | Tone mapping to SDR (same as `coroom_codec::color::tone_map`): identity up to the knee, Reinhard shoulder on max(RGB), negatives clipped. |
| `tone_map_peak(rgb, peak)` | `tone_map` up to `peak` (≥ 1) instead of 1: the soft clip of the HDR output. |
| `output(rgb, color, mode)` | What the shader writes for a pixel already in R′G′B′: SDR input clamped to [0, 1]; PQ input to nits, relative to 203 nits, BT.2020 → BT.709, then SDR tone map + sRGB (clipped at 1) or HDR soft clip to headroom + extended sRGB. |
| `f16_to_f32(bits)` | Reads an IEEE 754 half as `f32` (for reading `Rgba16Float` targets), including subnormals, infinities and NaN. |

Known values (tests): BT.709 limited bars (235/16/63,102,240/173,42,26/32,240,118) invert to white, black, red,
green, blue; P010 BT.2020 code 940 is white, 64 black, BT.2020 red returns red; full range has no offsets; PQ
0.580689 ≈ 203 nits (white in both outputs), PQ 0.751827 ≈ 1000 nits (saturates in SDR, 1000/203 = 4.93 linear in
HDR with headroom 8, below the knee 7.2; stays ≤ 1 with headroom 1); `pq_to_nits(1.0) = 10000`.

## hdr

HDR output of the window. `wgpu` 30 configures the surface with an HDR colour space (`SurfaceColorSpace`); coroom
uses `Rgba16Float` with **`ExtendedSrgbLinear`** (scRGB), offered always by DX12 and by Vulkan when the compositor
has `VK_EXT_swapchain_colorspace` with HDR (on Linux, Mesa with the Wayland colour-management protocol).

The interface (`iced_wgpu`, no gamma correction) writes sRGB-space values, and HDR video writes extended sRGB
(`crate::OutputMode::Hdr`). To leave `iced` untouched, both are drawn into an intermediate `Rgba16Float` texture
(`HdrOutput::target`) and a final pass (`HdrOutput::composite`) brings it to the linear surface: signed
`srgb_to_linear` and scaling to the screen's SDR white (`sdr_white_scale`: on Windows scRGB 1.0 is 80 nits and SDR
white is the "SDR content brightness" setting; where unknown, 1.0). Cost: one read and one write of the
intermediate texture per frame.

- `HDR_FORMAT = Rgba16Float`: surface and intermediate texture format in HDR.
- `sdr_white_scale(info)`: how many times 1.0 (scRGB, 80 nits on Windows) the screen's SDR white is, if `wgpu`
  knows it (`sdr_white_nits / 80`, finite and positive); otherwise 1.0 (the `wgpu` convention: 1.0 is SDR white).
- `headroom(info)`: screen headroom in multiples of SDR white (`tone_map_headroom`, finite, at least 1; 1.0 if
  unknown).
- `Params { scale: [f32; 4] }` (uniform): x = scale to SDR white; y, z, w unused.
- `HdrOutput::new(device, surface_format)`: final pass towards a surface of `surface_format` (normally
  `HDR_FORMAT`); no blending; full-screen triangle; `textureLoad` per pixel; alpha written as 1.
- `set_scale(queue, scale)`: SDR white scale (`sdr_white_scale`), negative clamped to 0.
- `target(device, size) -> &TextureView`: view of the intermediate texture of `size` (each side at least 1;
  recreated when the size changes) to draw the interface and the video into, in `HDR_FORMAT`; usages
  RENDER_ATTACHMENT, TEXTURE_BINDING, COPY_SRC, COPY_DST.
- `texture()`: the intermediate texture (for reading it in tests).
- `composite(encoder, surface)`: records the final pass from the intermediate texture to `surface` (same size),
  clearing to black; does nothing before `target` was called.
- `Debug` shows only `size`.

Test: with SDR white 240 nits and max 1000 nits, scale 3.0 and headroom 1000/240; composite of extended sRGB
values (including above 1 and negative) gives `srgb_to_linear(v) * 2.5` within 1 % (lavapipe in the container).

## offscreen

Windowless presenter that draws into a texture and lets the pixels be read back. It uses the same pipeline and
shader as `crate::layer::VideoLayer`, so it checks the YUV → RGB conversion and scaling without a screen (e.g. with
lavapipe in CI).

- `FORMAT = Rgba8Unorm` (private): target format, without sRGB, like the window presenter's view.
- `OffscreenPresenter`: draws into a fixed-size `Rgba8Unorm` texture (or `Rgba16Float` to test HDR output).
- `new(width, height)`: target of `width × height` (sides at least 1). Fails with `RenderError::Unsupported` if
  there is no graphics adapter.
- `hdr(width, height, headroom)`: like `new`, with HDR output in extended sRGB (`Rgba16Float`, see `crate::hdr`)
  and the given headroom.
- `adapter()`: adapter in use. `has_16bit_textures()`: whether the device has 16-bit norm textures (P010 without
  dropping to 8 bits).
- `read_pixels_f32()`: reads an `Rgba16Float` target as RGBA `f32`; other format →
  `Unsupported("the target is not Rgba16Float")`.
- `read_pixels()`: reads the target as tightly packed RGBA rows (`width × 4` bytes per row); other format →
  `Unsupported("the target is not Rgba8Unorm")`.
- Readback (`offscreen::readback`): copies to a buffer with rows padded to `COPY_BYTES_PER_ROW_ALIGNMENT`, waits
  for the GPU and strips the padding. If the receiver is gone nobody waits for the map result (send errors are
  ignored). Errors: `Backend("waiting for the GPU: …")`, `Backend("the texture readback did not finish")`,
  `Backend("texture readback: …")`.
- `Presenter` impl: `present_mode` = `Immediate`; `resize` rejects a zero side with `Unsupported("zero size")` and
  recreates the target; `set_cursor`, `set_cursor_image`; `present` uploads the frame, sets the cursor image,
  places the video over the whole target, clears to black and draws.

Test expectations (lavapipe): flat I420, NV12 and I444 frames convert to the expected RGB within ±3 (BT.709 limited,
same matrix as `coroom_codec::convert`), switching NV12 ↔ I420 on the same presenter changes the texture layout;
P010 HDR10 on SDR targets matches `color::output` (reference white code 573 almost white, ≥ 245); on HDR targets
1000 nits (code 723) exceeds 1.5 and SDR content matches SDR; the cursor shape is drawn at its hotspot (starts at
`(x − hotspot_x, y − hotspot_y)`, transparent parts show the video) and without a shape the white fallback square
returns; a 64×32 video in a 64×64 target gets 16-pixel black bands top and bottom and the cursor (48, 16) of the
video lands at (48, 32) of the target as an 8-pixel white square.

# coroom-codec: ffmpeg::import, ffmpeg::import::chain, ffmpeg::import::importer, ffmpeg::import::importer::dmabuf, ffmpeg::import::importer::texture, ffmpeg::import::cache, ffmpeg::import::drm, ffmpeg::import::d3d11

## ffmpeg::import

Zero-copy import of capture images into the encoder's *hw frames*.

**Linux (DMA-BUF)**: the image is wrapped in an `AV_PIX_FMT_DRM_PRIME` `AVFrame` (with an
`AVDRMFrameDescriptor` built from its planes, `drm_descriptor`) and mapped with `av_hwframe_map`
into a *hw frames* context of the encoder's device. PipeWire reuses its 4 to 16 buffers (each time
with a fresh `dup` of the fd), and mapping is expensive (`vkImportMemoryFd`, `vkCreateImage` and its
binding per frame): the mapping is cached by buffer identity (`DmaBufKey`: the DMA-BUF inode, unique
per buffer since Linux 5.3, plus offsets, strides, modifier, format and size) in an LRU cache of
`MAPPED_CACHE` entries, emptied when the size changes (the importer is rebuilt).

| Encoder | Mapping | Colour conversion (GPU) | What the encoder receives |
|---|---|---|---|
| Vulkan Video | DRM → `AV_PIX_FMT_VULKAN` (`VK_EXT_image_drm_format_modifier`) | `scale_vulkan=format=nv12` | NV12 Vulkan images |
| VA-API | DRM → `AV_PIX_FMT_VAAPI` (imported surface) | `scale_vaapi=format=nv12` (BT.709) | NV12 VA surfaces |
| QSV | DRM → VA-API as above | `scale_vaapi`, then `hwmap=derive_device=qsv` | NV12 QSV surfaces |
| NVENC, AMF | none (FFmpeg 8.1 imports DMA-BUF neither into CUDA nor AMF): capture uses shared memory | | |

**Windows (D3D11)**: the Windows.Graphics.Capture texture is copied **on the GPU**
(`CopySubresourceRegion`, no CPU round trip) into a texture of the encoder's `AV_PIX_FMT_D3D11` pool,
created on the same `ID3D11Device` as the capture. NVENC and AMF take those BGRA textures as they
are; QSV goes through `hwmap=derive_device=qsv,scale_qsv=format=nv12`; Vulkan Video through
`hwmap=derive_device=vulkan,scale_vulkan=format=nv12` (if FFmpeg 8.1 cannot map D3D11 → Vulkan on
that machine, the mapping fails and the path drops to CPU).

**Fallback mode**: if the encoder does not open with the conversion's *hw frames* (e.g. the
`scale_vulkan` images lack the `VIDEO_ENCODE_SRC` usage on that driver), the importer switches to
the download mode: the same chain ends in `hwdownload` and the encoder receives NV12 in CPU memory
(copies are counted).

**Resolution cap**: if the captured image is larger than what fits in the cap
(`coroom_proto::video::fit`), the same conversion filter scales it down (`w=…:h=…` on
`scale_vulkan`, `scale_vaapi` or `scale_qsv`), with no extra pass or copy; the encoder already sees
the reduced size. On Windows, per path:
- **QSV**: `scale_qsv=format=nv12:w=…:h=…` after the `hwmap`; **Vulkan Video**:
  `scale_vulkan=…:w=…:h=…` after the `hwmap` (both in the same pass as the conversion).
- **NVENC and AMF**, which take the capture's BGRA textures as they are (no filter): only when
  scaling is needed `scale_d3d11` is inserted (FFmpeg 8: the D3D11 video processor,
  `ID3D11VideoProcessor`, on the GPU; options `width`/`height` positional, and `format=nv12`
  mandatory because without it every output is rejected; see `vf_scale_d3d11.c` at the commit
  pinned in `tools/ffmpeg.lock`). The encoder then receives already-reduced NV12. If the build lacks
  the filter (it depends on `d3d11va` at FFmpeg build time) or the graph does not open, the BGRA
  texture is downloaded to CPU unscaled (`hwdownload`, one copy) and the encoder's CPU path scales
  it with libswscale while converting (`ffmpeg::scale`), with the cost measured in
  `Encoder::cpu_scale` and a note in the log.
- **CPU-memory capture** (4:4:4, HDR or `COROOM_ZERO_COPY=0`): CPU path common to all systems;
  libswscale scales and converts in one pass before uploading to the GPU.

Items (all `pub(crate)` unless noted):
- `gpu_input_for(backend, device) -> GpuInput`: GPU images the encoder accepts without CPU copy.
  Linux: Vulkan Video → `DmaBuf` with the DRM modifiers the device imports (queried from `device`,
  or from a temporary Vulkan device; `None` if it cannot be created or reports none); VA-API and QSV
  → `DmaBuf` with `DRM_FORMAT_MOD_INVALID` (driver's implicit layout) and `DRM_FORMAT_MOD_LINEAR`;
  NVENC, AMF, software → `None`. Windows: NVENC, AMF, QSV → `D3D11`; Vulkan Video → `D3D11` only
  when `COROOM_ZERO_COPY=1` is forced (importing D3D11 textures into Vulkan crashes the app with
  current drivers), else `None`; others `None`. Other OSes: `None`.
- `ImportMode`: `Zero` (encoder receives the conversion's *hw frames*) or `Download` (chain ends in
  `hwdownload`; encoder receives NV12 in CPU memory).
- `Prepared`: per-frame importer output: `Hw(AVFrame)` ready for `avcodec_send_frame`, or
  `Cpu(RawFrame)` for the copying (fallback) path.
- `SourceKind`: `DmaBuf` (PipeWire) or `D3D11` (WGC texture). `SourceKind::of(image)`: kind of an
  importable image, `None` otherwise.
- `GpuImporter`: re-exported from `import::importer`.

## ffmpeg::import::chain

- `pix_fmt_for_fourcc(fourcc)`: FFmpeg pixel format for a 32-bit DRM capture format:
  XRGB8888 → `BGR0`, ARGB8888 → `BGRA`, XBGR8888 → `RGB0`, ABGR8888 → `RGBA`; others `None`.
- `conversion_chain(backend, source, scale)`: GPU colour-conversion chain per encoder, without the
  fallback's `hwdownload`. With `scale = Some((w, h))` the same filter also scales (`:w=…:h=…`).
  - DMA-BUF + Vulkan Video: `scale_vulkan=format=nv12:out_range=limited`.
  - DMA-BUF + VA-API: `scale_vaapi=format=nv12:out_color_matrix=bt709:out_range=limited`.
  - DMA-BUF + QSV: the VA-API chain, then `hwmap=derive_device=qsv,format=qsv`.
  - D3D11 + QSV: `hwmap=derive_device=qsv,scale_qsv=format=nv12`.
  - D3D11 + Vulkan Video: `hwmap=derive_device=vulkan,scale_vulkan=format=nv12:out_range=limited`.
  - D3D11 + NVENC/AMF: empty (textures taken as they are); when scaling,
    `scale_d3d11=<w>:<h>:format=nv12` (no `w`/`h` aliases: positional; `format` is required, only
    NV12 or P010 are accepted).
  - Any other pair: `None`.
- `filter_chain(backend, source, mode, scale)`: full chain for `mode`. `Zero`: the conversion chain.
  `Download`: the conversion chain without its QSV part (downloads straight from VA-API) followed by
  `,hwdownload,format=nv12`; if the conversion chain is empty, `hwdownload,format=bgra`.

## ffmpeg::import::importer

`GpuImporter`: importer for one image size and kind that delivers images of `output` size (the
captured ones reduced to the cap when they do not fit). Fields: source kind, input size, output
size, mode, the landing *hw frames* context (where images are mapped or GPU-copied), its pixel
format, optional `HwFilter`, CPU copies of the last frame, the DMA-BUF mapping cache (Linux), the
D3D11 device (Windows), and derived devices that must live as long as the importer.

- `new(backend, device, image, size, output, mode)`: prepares importing images like `image` of
  `size` for encoder `backend` with device `device`; output measures `output` (equal to `size`, or
  smaller when the capture exceeds the cap: scaling goes in the conversion filter). Error
  `"<kind> images are not imported"` for non-importable images; dispatches to `new_dmabuf` or
  `new_d3d11`.
- `mode()`: mode in use. `matches(image, size, output)`: whether it fits that image kind, size and
  output (a new cap rebuilds the chain).
- `encoder_frames()`: *hw frames* context to open the encoder with in `Zero` mode (the filter's
  output, or the landing pool when there is no filter); `None` in `Download` mode.
- `copies()`: CPU copies of the last frame (0 in zero-copy mode, 2 in download mode).
- `prepare(image, frame_id, pts)`: lands `image` (map or GPU copy), stamps `pts` and colour tags
  (full-range RGB with BT.709 target matrix: `scale_vulkan` takes coefficients from the input,
  `scale_vaapi` from `out_color_matrix`), runs the filter, and returns `Prepared::Hw` frames, or in
  download mode `Prepared::Cpu` frames copied via `to_raw_frame`.
- `to_raw_frame(frame, frame_id)` (private): copies an NV12 or BGRA/BGR0 CPU frame (fallback output)
  into a packed `RawFrame`; errors on any other format or out-of-range size.

## ffmpeg::import::importer::dmabuf

- `new_dmabuf` (Linux): requires a DMA-BUF with a supported fourcc (error
  `"unsupported DMA-BUF format: …"`), a chain for the backend (error
  `"<backend> does not import DMA-BUF in FFmpeg 8.1"`) and an encoder device (error
  `"the <backend> encoder has no device"`). Landing context: Vulkan Video → the encoder device with
  `AV_PIX_FMT_VULKAN`; VA-API → the device with `AV_PIX_FMT_VAAPI`; QSV → a VA-API device derived
  from the QSV one (QSV on Linux builds on VA-API) with `AV_PIX_FMT_VAAPI`. The landing pool has
  `initial_pool_size = 0`; for Vulkan its image usage is restricted to `SAMPLED | TRANSFER_SRC`
  (what the conversion needs, and what the offered modifiers support). Elsewhere: error
  `"<backend>: DMA-BUFs are imported only on Linux"`.
- `map_dmabuf(image)`: returns the cached mapping if the buffer was seen before (`DmaBufKey`),
  otherwise a fresh one that is cached. Always returns a new reference (`av_frame_clone`) to the
  same mapping: filter and encoder take their own references and the cached one is unchanged.
- `map_dmabuf_fresh(image)`: builds the DRM frame and maps it with `av_hwframe_map` (`MAP_READ`)
  into the landing context.
- `check(what, ret)`: `Err("<what>: <FFmpeg error>")` for negative return codes.

## ffmpeg::import::importer::texture

- `new_d3d11` (Windows): requires a D3D11 texture and a chain (error
  `"<backend> does not take D3D11 textures"`). If the chain needs `scale_d3d11` and the build lacks
  it: in `Zero` mode the import fails (`"this FFmpeg build lacks scale_d3d11: …; they are
  downloaded to the CPU and scaled there"`), so the encoder drops to CPU and scales there; in
  `Download` mode the unscaled chain is used. Wraps the capture device (`d3d11::Device`), allocates
  a BGRA pool of `size`, and adds an `HwFilter` only for a non-empty chain. Elsewhere: error
  `"<backend>: D3D11 textures are imported only on Windows"`.

## ffmpeg::import::cache

- `MAPPED_CACHE = 16`: DMA-BUF mappings kept; PipeWire negotiates at most 16 buffers.
- `MAPPED_IDLE_FRAMES = 64`: frames without use after which a mapping is released: when the
  compositor allocates new buffers (other size, other list) the old ones never reappear and would
  otherwise be retained (with their GPU memory) until 16 different buffers displaced them.
- `MappedCache<K, V>`: mapping cache by buffer identity with two evictions: least recently used when
  full, and any entry idle for more than `idle` frames. Generic so it can be tested without DMA-BUF.
  `tick()` advances one frame per incoming image and drops idle entries; `get(key)` returns and
  marks as used now; `insert(key, value)` evicts the least recently used entry when full.
- `DmaBufKey` (Linux): identity of a capture DMA-BUF: per-plane inode (the same object under a
  different fd after each `dup`), offset and stride, plus modifier, fourcc and size. `of(image)` is
  `None` if any inode cannot be read (zero or failing `fstat`); the mapping is then not cached.

## ffmpeg::import::drm

- `drm_descriptor(image)` (unix): DRM descriptor of a DMA-BUF image: one object per distinct fd
  (with its size and the image modifier) and one layer with one plane per image plane (object
  index, offset, pitch). Error when the image has no planes or more than `AV_DRM_MAX_PLANES`.
- `object_size(fd)`: size of a DMA-BUF object via `lseek(dup(fd), 0, SEEK_END)`; 0 if unknown.
- `drm_frame(image)` (Linux): `AV_PIX_FMT_DRM_PRIME` `AVFrame` pointing at `image`: `data[0]` is its
  descriptor and `buf[0]` a buffer that keeps the descriptor and duplicates of the plane fds alive
  while FFmpeg uses the frame. It does **not** retain the PipeWire buffer (`keepalive`): FFmpeg's
  Vulkan filters release their input only when reusing their execution context (tens of frames
  later), and with it retained the capture ran out of buffers and stalled after a few frames. The
  buffer is retained by the encoder until the frame's packet comes out, when the GPU has read it.

## ffmpeg::import::d3d11

Windows only. FFmpeg D3D11VA device wrapping the capture's `ID3D11Device`, and GPU copy of each
captured texture into the encoder pool.
- `POOL_SIZE = 8`: fixed pool textures (QSV needs a texture array of known size).
- `Device::new(device)`: enables multithread protection on the immediate context (capture and
  encoder use it from different threads) and initialises a D3D11VA `AVHWDeviceContext` over it.
- `Device::context()`: the FFmpeg device context.
- `Device::pool(size)`: initialised BGRA `AV_PIX_FMT_D3D11` frames context of `size` with
  `BIND_RENDER_TARGET | BIND_SHADER_RESOURCE` (copyable and samplable: NVENC, AMF and D3D11 video
  filters).
- `Device::copy_into_pool(pool, image)`: GPU copy of `image` into a new pool texture; error if the
  texture belongs to another D3D11 device.

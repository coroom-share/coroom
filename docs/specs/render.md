# coroom-render

## Cargo.toml
- Crate `coroom-render`: Coroom video presentation with wgpu (window device, video layer, local cursor).
- `ash` dependency: zero-copy import of the decoder's Vulkan images.

## overview
- Defines the `Presenter` trait (what the pipeline's `present` thread does with each frame) and video as a UI layer:
  the window's `wgpu::GpuContext` (a single `wgpu::Device`, Vulkan backend, D3D12 on Windows, shared by the `iced`
  UI and the video) and `layer::VideoLayer`, which the video widget draws inside the UI pass.
- Imports the decoded image without copies, scales on the GPU, presents in Immediate or Mailbox mode (VRR if
  available) and draws the cursor locally from the host's metadata.
- The image arrives in CPU memory and is uploaded without CPU conversion: either as one buffer with planes at
  offsets (`PresentImage::Planar`, what the decoder hands over, not split: I420 and I444 into three textures, NV12
  and P010 into two; the buffer returns to its pool on drop via `Recycle`), or as loose planes
  (`PresentImage::I420`, `PresentImage::Nv12`, ...), or as a Vulkan image from the decoder
  (`PresentImage::Vulkan`) created on the presenter's own `VkDevice` (`wgpu::GpuContext::vulkan_share`), imported
  into `wgpu` without copy (`texture_from_raw`) and synchronised with FFmpeg's semaphore.
- The cursor is drawn with its real shape (`CursorImage`, RGBA texture with hotspot) or, until it arrives, a white
  square. `Presenter::cpu_copies` says whether the last frame went through the CPU.
- Modules: `wgpu` (window device, surface, adapter selection, Vulkan import via `wgpu::VideoImporter`); `layer`
  (video inside the UI pass); `offscreen` (same drawing into a readable texture, for tests); `overlay`
  (`overlay::OverlayBlit`, UI texture over the video: the window compositor draws video as soon as it arrives and
  the already drawn UI on top); `NullPresenter` (draws nothing; used by headless mode).
- Statistics (the former `egui` overlay) are now a UI panel.
- `yuv.wgsl` converts with the stream's matrix (`ColorInfo`): BT.709 limited range (the same as
  `coroom_codec::convert`) or BT.2020 with PQ for HDR, presented on an HDR surface if any (`hdr`) or tone-mapped to
  SDR (`color`). Accepts 4:2:0 (I420, NV12), 4:4:4 (I444) and 10-bit (P010).
- Crate root keeps every module declaration and re-exports all public types at the root (paths unchanged).

## Modules

- [types](render/types.md): `frame`, `planar`, `vulkan`, `presenter`
- [video](render/video.md): `video`, `video::params`, `video::planes`, `video::upload`, `yuv.wgsl`
- [wgpu](render/wgpu.md): `wgpu`, `wgpu::queues`, `wgpu::plan`, `wgpu::device`, `wgpu::adapter`, `wgpu::context`, `wgpu::surface`, `wgpu::import`
- [output](render/output.md): `overlay`, `layer`, `color`, `hdr`, `offscreen`

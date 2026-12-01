# coroom desktop: `probe`

## overview

The local latency test (`coroom probe`): the `coroom_session::loopback` pipeline with the chosen
source and a `coroom_render` presenter. Items carry no doc comments: documentation lives in this
spec.

- `Source`: `Synthetic` (a pattern at a fixed rate), `Screen` (the `ScreenCast` portal on Linux,
  the primary monitor on Windows) and `Nothing` (a voice and chat room, for `coroom host` only; the
  test needs video); `Source::label` is its readable name.
- `ProbeOptions`: source, pipeline configuration, codec and the encoder and decoder backends
  (`None`: the best that works); the default is OpenH264 on both ends (the reference). Its
  `Display` is the one-line description printed before the test.
- `make_capturer` creates the source. With the portal permission remembered from a previous run
  (and saving the one it gives now), the system dialog does not appear on every test.

## the pipeline (`pipeline`)

- `start_pipeline`: starts the pipeline with the requested codec and backends (or the best that
  work) and the presentation `sink`, the decoded image in CPU memory. `start_pipeline_with` takes
  the decoder output `output` (on the GPU for a presenter that shares its device, or headless).
  `unavailable` is the message when the requested backend is not on this computer.
- `incomplete_presented`: presented frames missing a timestamp (should be zero).
- `run_headless`: runs the test without a window with `NullPresenter`. With `config.frames` set to
  `None` it lasts until `until_stopped` returns (for example, on Enter). Without a window there is
  nowhere to show the image: GPU decoders keep it on the GPU (zero copy; software ones in CPU memory
  as always).

## frames (`frame`)

- `PresenterSink` adapts a `coroom-render` `Presenter` to the last stage of the `coroom-session`
  pipeline, reusing the last converted cursor shape while it does not change.
  `PresenterSink::presenter` borrows the wrapped presenter (test
  `probe::tests::cursor_shapes_reach_the_presenter`).
- `VulkanBridge` joins the Vulkan image of `coroom-codec` (FFmpeg) and that of `coroom-render`, two
  crates that do not know each other (architecture §5). `PoolBridge` joins the decoder's buffer
  pool and the image buffer of `coroom-render`, which returns it when released.
- `decode_output_for`: where the decoder should leave images for this presenter: on its Vulkan
  device if it shares it (zero copy), otherwise in CPU memory. `to_shared_device`: the
  `coroom-render` device with the `coroom-codec` types (the `wgpu` device lives as long as its last
  user). `to_color_info`: the colour space across the two crates.
- `to_present_frame`: converts a `coroom-codec` frame (I420, NV12, I444 or packed P010, or a GPU
  image) into a `coroom-render` one without converting colour (the shader understands all), without
  splitting or copying planes (they travel in their buffer with their offsets) and without copying
  GPU images. The buffer returns to the decoder's pool when the presentation releases it. Opaque GPU
  images (headless) become `PresentImage::Gpu`, which the null presenter accepts; non-output ones
  (a capture DMA-BUF) are refused. `to_cursor_image`: the capture's cursor shape for
  `coroom-render`.

## tests

`tests/probe.rs` runs the test in process: synthetic source 1280×720 at 60 fps, 120 frames, null
presentation, H.264 (OpenH264). Every one of the 120 frames is presented and has the eight
timestamps (frames still in flight when stopping count as neither presented nor dropped). That
≥ 95 % of the encoded frames reach the screen and that the total p95 is under 150 ms are timing
bounds (`timing_assert!`): losses here come from transport, reassembly, decoding and presentation
(zero in the local loop), and "latest wins" drops at the encoder input measure the runner's CPU.
These are loose regression bounds for CI runners; the real gate (p95 < 25 ms at 1080p60) is
measured by hand on the reference machine with
`cargo run --release -p coroom -- probe --headless --frames 600`. A second test runs software AV1
(SVT-AV1 → dav1d) at 640×360: the whole pipeline works with FFmpeg, the cursor reaches the
presentation with its shape and the summary names the codec; a per-stage summary says where it
stopped if it ever hangs.

# coroom desktop: video, compositor and frame pacing

Items carry no doc comments: documentation lives in this spec.

## video in the UI (`ui::video`)

- `VideoFeed`: a session's (or the host preview's) latest frame with its cursor. The pipeline's
  `present` thread leaves it here (`FeedSink`) and, when the source is in the window, the
  `Compositor` composes and presents it **on that same thread**, without waiting for the UI to
  rebuild: the latency ledger's present mark is the real one. Without a compositor (screenshots,
  tests) whoever draws the UI shows it. The `present` thread waits at most `SHOW_TIMEOUT` (100 ms)
  for the window to show a frame (a minimized window never stops the pipeline: the latest wins).
- `video_view`: the `iced` widget taking the video's place. With a compositor it only records where
  (`VideoFeed::set_area`, called from the widget's `prepare`, inside the UI draw; calling the
  compositor there would take its lock again on the same thread); without one it draws the frame
  with `coroom_render::layer::VideoLayer` in the UI pass on the same `wgpu::Device`. I420/NV12
  planes are uploaded (one CPU→GPU copy); decoder Vulkan images are imported without a copy with
  the shared device's `coroom_render::wgpu::VideoImporter`.
- `CursorPump`: the host cursor travels apart from the video; with a compositor each new position
  is composed over the last frame from its own thread, at most once per `CURSOR_PERIOD` (8 ms,
  ~120 Hz; the latest position wins), without waiting for the next frame nor blocking the control
  thread. `CursorCache` keeps the last converted shape.
- HDR headroom (`set_hdr_headroom`), set by the window for an HDR surface: the display's headroom in
  multiples of SDR white for HDR video (`coroom_render::hdr::headroom`).

## the compositor (`ui::compose`)

The video is presented as soon as it arrives, without waiting for the UI. The UI is drawn into its
own texture only when it changes (events, animations) and the `Compositor` composes the final image
from whichever thread has something new: `present` with a frame (`present_video`) or the window
with the UI (`draw_ui`). Composing is: background, the video layers (`VideoLayer`, one per
`VideoFeed`) in the rectangle the UI gave them, and the UI texture on top with premultiplied alpha
(`OverlayBlit`); in HDR everything goes to `HdrOutput`'s intermediate texture and its final pass to
the surface.

Two locks order the threads. The state lock (`inner`: surface, layers, textures) is taken briefly:
to compose and to swap the UI textures. The UI is drawn into a **back** texture without that lock
(double buffer: `present` keeps composing the front one while `iced` draws) and then swapped and
composed. The `submit` lock orders queue submissions: a zero-copy Vulkan import leaves its semaphore
for the **next** submission, so the UI's submission must not slip between importing and presenting;
that is the only time `present` waits for the window, never for a UI rebuild.

With video arriving the UI adds no frames: `Present::WithVideo` leaves its texture ready and the
next video frame presents it; if the window wants another animation frame (`want_ui_frame`) that
frame wakes it. `video_interval` says whether video keeps arriving, measured by its own rate (an
exponential average). A surface the GPU can no longer present to (the desktop closed the window's
connection) is never reconfigured or composed again and the window closes. Vsync uses `Fifo`;
without it, the lowest-latency mode chosen at configuration (`Immediate` or `Mailbox`).

## frame pacing (`ui::pacing`)

Each animation is a function of time (`App::now`), so it looks the same at 60, 144 or 240 Hz and a
lost frame never delays it. While something moves (`App::animating`) the window draws one frame per
refresh of its monitor and none at rest (except full screen in a voice-only room,
`App::keeps_refresh`). The system sets the pace, never a guessed number (`FrameClock`):

- **Wayland**: the compositor's frame callback. Just before presenting the UI the window calls
  `pre_present_notify` and `winit` holds the next `RedrawRequested` until the callback: the real
  rate (also with VRR), and none while hidden.
- **Windows**: the desktop compositor's next vblank from `DwmGetCompositionTimingInfo`
  (`desktop_vblank`, `vblank_ahead`).
- **X11 and others**: the period the window's monitor reports, re-read when the window moves; if it
  reports none, nothing animates and the next draw shows the final state.

`next_frame` returns `Now`, `WithVideo { fallback }` (with video in front and arriving, the next
video frame presents the UI; if video stops, nothing within twice its own interval, the UI draws by
itself) or `None`. `DrawTimes` records the UI draws (rebuild, draw, present) for the diagnostics
"UI draw" stage: p50 and p95 in µs.

## public entry points and their tests

Tests are under `ui::video::tests` and `ui::pacing::tests`.

| Item | What it does | Test |
|---|---|---|
| `Wake` | the callback a feed calls to make the window draw again | `without_a_compositor_the_present_thread_waits_until_the_window_shows_the_frame` |
| `VideoFeed::detached` | a feed with no importer, no compositor and a no-op wake (screenshots, tests) | `a_detached_feed_starts_empty_and_counts_its_copies` |
| `VideoFeed::is_composited`, `VideoFeed::has_frame`, `VideoFeed::frame_size` | whether a compositor presents it; whether a frame arrived and its size | same; `without_a_compositor_…` |
| `VideoFeed::push_and_wait` | keeps the frame and waits up to `timeout` until the window shows it; `false` if closed or late (with a compositor, answers at once) | `without_a_compositor_…` |
| `VideoFeed::commit_shown` | the UI draw marks the uploaded frame as shown and wakes the waiting `present` thread; nothing if nothing new was uploaded | same; `a_detached_feed_…` |
| `VideoFeed::cpu_copies` | CPU→GPU copies of the last uploaded frame (0 for an imported Vulkan image), for the statistics | `a_detached_feed_…` |
| `VideoPrimitive`, `VideoPipelines` | the `iced` shader primitive of `video_view` and its per-feed `VideoLayer`s; with a compositor `prepare` only records the area | `tests/shots.rs::every_screen_renders_in_light_and_dark` (video scenes without a compositor) |
| `FrameClock::period` | a refresh rate in millihertz as a period; `None` for 0 or unknown | `the_monitor_sets_the_pace` |
| `NextFrame` | `Request` (the compositor's callback), `At(instant)`, `WithVideo { fallback }` or `Never` | `the_monitor_sets_the_pace`, `nothing_is_assumed_without_a_clock`, `with_video_the_ui_rides_its_frames` |
| `DrawTimes::WINDOW`, `DrawTimes::record`, `DrawTimes::len`, `DrawTimes::p50_p95` | the last 600 draw durations in µs, their count and nearest-rank p50/p95 (`None` when empty) | `draw_times_keep_a_window` |

`Compositor` needs a window surface, so its methods have no headless test; the window drives them
(`ui::runner`): `Compositor::resize` and `Compositor::configure_hdr` reconfigure the surface (the
latter returns the new `SurfaceSetup` or the `RenderError`, and rebuilds the blit and layers when
the format changes), `Compositor::set_vsync` switches between `Fifo` and the low-latency mode,
`Compositor::rejected` says the surface can no longer be presented to, `Compositor::ui_pending`
says a UI texture waits for the next video frame, and `Compositor::register` (called by
`VideoFeed::new`) adds a feed to compose. `Compositor::is_hdr`, `Compositor::presented` (frames
presented) and `Compositor::render_format` have no caller.

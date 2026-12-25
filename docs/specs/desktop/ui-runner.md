# coroom desktop: the window (`ui::runner`)

## overview

The window: `winit` + `iced_winit` + `iced_wgpu` at a low level, with a single `wgpu::Device`.
High-level `iced` 0.14 (`iced::application`) creates its own `wgpu` device; zero-copy video needs
the presenter's, opened with Vulkan Video queues and extensions
(`coroom_render::wgpu::GpuContext`). So the window runs its own loop (like `iced`'s `integration`
example): it creates the surface and device, mounts `iced_wgpu::Engine` on them, converts `winit`
events with `iced_winit::conversion`, builds the UI with `iced_runtime::UserInterface` and draws it
with the video in the same pass. Items carry no doc comments: documentation lives in this spec.

| File | Holds |
|---|---|
| `runner.rs` | `TITLE`, `INPUT_SYNC`, `Launch` (the app, `coroom probe` or `coroom join` with a window), `UserEvent` (a UI message, a new frame), `WindowInput`, `Ready`, `Pass`, `Runner` |
| `handler.rs` | `run`, the `ApplicationHandler`, frame clock and monitor period |
| `open.rs` | opening the window, surface, GPU, compositor and the first state |
| `effects.rs`, `operate.rs` | the event queue, UI passes, dispatch and effects; what is done to the widgets from outside (the chat field's focus, a cursor or the chat list to its end) |
| `events.rs`, `window_state.rs` | window events: state changes, key capture for Settings, routing to the game or the UI |
| `input.rs`, `video.rs`, `shortcuts.rs` | guest input capture, the video's place and size, shortcuts |
| `frame.rs`, `state.rs` | surface reconfiguration, HDR, vsync, drawing and frame scheduling; appearance, monitor, exit, IME and wake-ups |
| `keys.rs` | key names, shortcut keys, renderer and HDR output helpers |
| `pictures.rs` | the chat image work only the window can do: `drag` (the files over it, from `clip::drops::Drops`: each event, and what was dropped once the loop is about to wait), `paste_text` (the clipboard's text goes to the editor as if typed) and `upload` (a big image goes to graphics memory on the renderer's thread) |

`run` opens the window and runs it until it closes; with `Launch::Probe` and `Launch::Join` it
returns how the session ended, with its latency summary. Its own reason comes before the loop's:
when the GPU can no longer show the window the desktop closed the connection and `winit` exits with
a code that does not explain it. A version that failed to install is reported once on start.

## what owning the window gives

- **Full screen** (`F11`, the bar's button) with `Window::set_fullscreen`.
- **Immersive mode**: cursor captured (`CursorGrabMode::Locked`, or `Confined` and recentred, since
  raw deltas do not depend on it) and hidden, with the raw deltas of `DeviceEvent::MouseMotion`.
- **Raw events for `InputCapture`**: with the video in front the keyboard goes to the game when
  permitted (except `F11`) and the mouse too when the UI does not use it (a click on the bar never
  reaches the host; with the cursor captured nothing reaches the UI), from the guest's click on the
  image (click to capture, like QEMU) until `Ctrl+Alt+R` (which also presses the button of a guest
  room pill, `guest::Msg::PressAlert`) or focus loss; released, `Esc` belongs to
  the app again. In desktop mode the cursor position goes to the host **before** the UI sees it.
  Without forwarding, the rail destinations (`Ctrl+1/2/3`, `Ctrl+,`) belong to the app. The mouse
  back button goes one level back (over the video it is the host's). The capture measures the video
  without the rail (`video_left`, `video_size`, positions from the video's corner).
- **One draw per refresh**: window events are converted and queued (`Ready::queue`; consecutive
  cursor moves merge into the last) and the UI receives them all at the next `RedrawRequested`
  (as `iced_winit` does), not rebuilt per event (a 1 kHz mouse would rebuild it a thousand times a
  second). Only a click or the wheel with the video in front pass at once (`process_now`), since
  the app must know whether the UI used them before giving them to the host. With the video in
  front, moving the cursor only redraws over something reactive (`pointer_over_ui`).
- App shortcuts (`Ctrl+Q`, `Ctrl+,`, `F11`, `Esc`, `Tab` and `Shift+Tab`), the clipboard
  (`window_clipboard`) and input methods (IME).
- **Chat over the video**: while its field has focus the keyboard belongs to the UI (keys held in
  the game are released on the host when it gains focus); `Esc` returns the keyboard to the game
  without closing the panel and the `Ctrl+Alt` room shortcuts keep working. AltGr is neither Ctrl
  nor Alt (`AltGr+Q` types `@` and does not leave the room). With a dialog open the room shortcuts
  wait.
- **A click never moves what it presses**: a press outside the chat field takes its focus, and with
  it the hint line under it, so the buttons above would leave the pointer before the release and
  the click would be lost. The focus change waits for the release (`typing_settles`).
- **Chat image viewer**: it covers the video, so the keyboard and mouse belong to the UI
  (`video_in_front` is false): `←` and `→` go to the previous and next image (`viewer_key`), `Esc`
  closes it, `Tab` does not reach the fields underneath, with or without modifiers, and the
  `Ctrl+Alt` room shortcuts and the push-to-talk key keep working (`talks_with_video_covered`).
- **Pictures on screen**: with images in the chat every draw also looks at the layout
  (`chat::in_sight`), which tells the chat which ones the list shows
  ([`chat-images.md`](chat-images.md)).
- **Redraw on request of the renderer** (`redraw_shell`): `iced_wgpu` uploads images over 2 MiB on
  its own thread and asks for a draw when they are ready; without it they would appear with the
  next draw for another reason.
- **Vsync** optional (guest Settings or the Connection panel): `Fifo`. Otherwise the surface uses
  the lowest-latency mode it offers (immediate, mailbox or FIFO, in that order), also at 120 fps.
- **HDR**: with HDR in Settings and a surface that supports it (`GpuContext::hdr_available`), the
  surface is `Rgba16Float` with `ExtendedSrgbLinear`; UI and video are drawn into the intermediate
  texture of `coroom_render::hdr::HdrOutput` and a final pass takes it to the surface. Changing the
  setting rebuilds the surface and the `iced` engine live; a display without HDR shows HDR video
  tone mapped.

## input sync

Every `INPUT_SYNC` (100 ms) permissions and the host's frame size reach the guest's capture. After
each app change, if the video is no longer in front (a dialog such as the hand-over offer, another
rail page, the video turned off) keyboard and mouse go to the UI and held keys, the cursor and the
push-to-talk key are released on the host; from another page the gamepad pauses (still connected,
idle). With the video off, the push-to-talk key is still handled outside the capture (no dialog on
top and not typing); letting it go always counts, also with a dialog that came while it was held
(`talk_key`). Without the gamepad thread the room says so instead of looking as if no gamepad were
connected. Closing the window with a room open asks, as `Ctrl+Q` does. After a focus return Ctrl and
Alt are re-read from the system without sending anything. Changing a shortcut in Settings takes the
next key.

## drawing and pacing

- A pass rebuilds the UI with the new state before drawing (as `iced_winit`), so the state before
  a click is never shown. The UI goes to its texture (transparent where it draws nothing, so the
  video shows below) and the compositor puts it over the background and video and presents; with
  the video in front and arriving, the next video frame presents it (`Present::WithVideo`), and a
  draw left waiting for the video goes out on its own if the video stops.
- `schedule_frame` asks the next animation frame at the compositor's pace (`ui::pacing`) when
  something moves or the window must follow the monitor refresh (`App::keeps_refresh`). With the
  keyboard and mouse taken or in immersive mode nothing animates (they are read on this thread) and
  the UI makes no sound; hidden, nothing either. On Wayland the next `RedrawRequested` waits for
  the compositor's frame callback.
- `next_wake`: the app's deadlines run even when the window does not draw (hidden, no frame
  callback), so the `Tick` goes there, not only on draws. The window closes when the app finished
  (`Ctrl+Q` confirmed, or the room ended in `probe`/`join`) or the GPU can no longer show it.
- `save_settings_now` saves on this thread on the closing paths; "Restart and update" closes the
  window and `main` opens the new version (`update::finish_restart`).
- `key_name`: the short name of a physical key as stored in the settings when capturing the
  push-to-talk key (`KeyA` → `A`, `Digit5` → `5`, otherwise the `winit` name such as `F12` or
  `CapsLock`), readable back with `keycode_from_name`. Test:
  `ui::runner::tests::keys_have_short_names`.

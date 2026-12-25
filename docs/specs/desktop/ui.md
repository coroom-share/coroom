# coroom desktop: the UI module (`ui`)

The desktop app: `coroom` without arguments. Items carry no doc comments: documentation lives in
the specs. The design system (colours, type, icons, components) is in `coroom-ui`.

| Module | Spec |
|---|---|
| `app`: state, messages and effects; pure (tested and captured without a window) | [`ui-app.md`](ui-app.md) |
| `screens`: login, home, friends, host, guest, chat, settings, account, diagnostics, updates | one spec per screen in this folder |
| `focus`: `Tab` and `Shift+Tab` with wrap-around | below |
| `avatars`: avatars in memory, the ones to request and the own one | [`ui-avatars.md`](ui-avatars.md) |
| `backend`: runs effects on threads and reports with messages | [`ui-backend.md`](ui-backend.md) |
| `runner`: the window (`winit` + `iced_winit` + `iced_wgpu` on the video's device) | [`ui-runner.md`](ui-runner.md) |
| `compose`, `video`, `pacing`: compositor, video widget, frame pacing | [`ui-video.md`](ui-video.md) |
| `settings`: `settings.toml` in the data directory | settings spec |
| `notify`, `sound`, `tones`, `ui_sound`: notices, tones and UI sounds | [`ui-sound.md`](ui-sound.md) |
| `system`: system light/dark, accent, font and motion | [`ui-system.md`](ui-system.md) |
| `stats`: figures for the stats panel | below |
| `shots`: offscreen screenshots with sample data | [`ui-shots.md`](ui-shots.md) |

## screens

Each screen has its state, its messages (`Msg`), its reducer (`update`, without side effects: it
returns `app::Effect`s), what it does with the backend's results (`on_event`) and its view.

## keyboard focus (`focus`)

`Tab` and `Shift+Tab` walk the focusable fields in UI order and **wrap around** at the end or the
start, as GNOME and KDE do (`iced`'s `focus_next` leaves the window without focus after the last
field; from there the same operation focuses the right end). The window (`runner`) and the focus
order test (`tests/focus.rs`, through `shots::ShotRenderer::focus_order`) use the same code, so the
test proves the real logic. `focus` returns how many focusable fields there are and which one has
focus; `move_focus` moves it.

## figures (`stats`)

Figures as the UI shows them: decimal comma, units after a thin space and roundings readable at a
glance.

- `number` (fixed decimals), `ms` (`12,3 ms` under 100, `140 ms` above), `p50_p95` (from µs),
  `kbps` (`850 kbit/s` or `8,4 Mbit/s`), `percent` (one decimal), `bytes` (`512 B`, `1,5 MB`,
  `8,20 GB`).
- `MS_WIDEST`, `KBPS_WIDEST`, `PERCENT_WIDEST`: the widest values of each shape (an 8, the widest
  digit in almost every font, in every position), to size fixed-width slots
  (`coroom_ui::widget::figure`).
- `clock`: a countdown in minutes and seconds (`0:42`, `1:05`) in a slot measured with
  `CLOCK_WIDEST` (under ten minutes), since it changes every second. `elapsed`: time since a live
  stream started (`0:42`, `12:04`, `1:02:03`) in a slot measured with `elapsed_widest`, which does not
  change in the first hour and grows once, to `h:mm:ss`.
- `latency`: a link's latency with one measure and one scale across the app (each guest's row, the
  guest's pill and bar, Diagnostics): the round-trip time in whole ms ("14 ms") and its level on the
  room's scale, RTT plus the typical pipeline (`QualityLevel::from_rtt_ms`), the same the guest uses
  to estimate quality before joining. Slot: `LATENCY_WIDEST` (up to 999 ms; beyond is "Bad" and the
  slot grows).

## tests

- `tests/shots.rs`: every screen in light and dark, offscreen; saved as PNG in `COROOM_SHOTS_DIR`
  when set, otherwise it only checks that each draws (a near-empty screen has few distinct colours)
  and one HiDPI capture at scale 2. Without a graphics adapter (not even `lavapipe`) it is skipped
  with a warning.
- `tests/ui_tree.rs`: the `iced` widget tree survives state and size changes as in the window: each
  scene is drawn several times keeping the cache between frames, resizing in between (start, small,
  narrow and 4K; the rail narrows or widens with the size), and the room chat is filled, emptied and
  written again. A tree that does not match its widget panics when measured ("Downcast on stateless
  state"), as happened when the chat was emptied. The chat field also keeps the focus when the images
  waiting above it leave.
- `tests/one_primary.rs`: one primary button per view. Every scene of Home, Friends, Login and Share
  (host) is drawn and the regions filled with the primary accent (`accent_bg`) the height of a button are
  counted: there is at most one. Share is the primary of Home, "Send request" that of Friends with
  the form open (none otherwise), and the update or version banners use normal buttons on Home; in the room "Let in" turns normal while
  "Share this" is offered (scene `09-room-join-request-switch`).
- `tests/disabled_reasons.rs`: the reason shown beside a disabled control (Join on Home, Share
  offline, the host's pause and source buttons) renders in both languages with at most 8 words.
- `tests/login_width.rs`: every sign-in step is drawn in light mode and no run of the card colour
  is wider than `size::NARROW` (440 px).
- `tests/menu`: drop-downs pick on release, the scrollbar of a long menu scrolls, and an open select
  joins its panel to the button with the beak (the column under the button's centre reaches the
  panel fill a beak's height before the columns beside it).

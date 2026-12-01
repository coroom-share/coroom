# coroom desktop: screenshots (`ui::shots`)

Screens drawn offscreen with sample data (fictitious: "Ana", "Bea", `coroom.example.com`). Items
carry no doc comments: documentation lives in this spec.

- `scenes` builds the app in each state worth reviewing, driving it with its own messages and
  events as in real use, in light and dark; `scene(name)` builds only one (`09-room-open-light`).
  Scene names (builder name plus `-light`/`-dark`) are shared with the screens' `shots` modules
  and other tests. `unit_scenes` and `UNITS` group the builders by screen for `coroom --check`
  ([`check.md`](check.md)). `SIZE` (1180×780) is the window at start; `NARROW` (900) and `WIDE`
  (1366, maximized on a 1366 px screen: the rail with icons and names) are the rail scenes.
- `ShotRenderer` (`shot_renderer.rs`) opens an adapter without a surface (`lavapipe` in containers)
  and draws with `iced_wgpu` into a texture on the device the window would open: `render(app,
  scale)` (1.0, or 2.0 for HiDPI) returns width, height and RGBA at the app's window size;
  `render_scrolled` first scrolls the first scrollable area with overflowing content (the page; the
  rail and an empty chat do not move); `interact` passes events to an element at a logical size
  with the pointer at each event's point and returns the published messages and the capture;
  `draw` renders a loose component in two passes; `focus_order` lists the focusable fields in
  `Tab` order with their ids and the focused index after each `Tab` (or `Shift+Tab`) press.
- `base` is the app every scene starts from; `samples.rs` holds the sample people, server probe,
  sign-in states (signed in, the server answers in 12 ms unless a scene says otherwise), friends,
  playing apps and a sample `coroom doctor` output; `frames.rs` a synthetic
  game frame and cursor for video scenes.
- Sample data matches the language of the render: `sample(en, es)` picks the text of the system
  language, and system lines are built from the catalog keys the real code uses. Apps in the samples
  are fictitious ("Orbit Browser", "Wavelet Voice"), never real products; `SAMPLE_FINGERPRINT` is a
  varied 64-digit hex, and one scene's data never contradicts another's (versions, keys, people). `tests/shot_samples.rs`
  fails when a shots or samples file names a real app.
- `tests/shots.rs` saves them as PNG in `COROOM_SHOTS_DIR` when set.

| Item | What it is | Test |
|---|---|---|
| `SERVER` | the sample server URL (`https://coroom.example.com`) of every signed-in scene | `tests/shots.rs::every_screen_renders_in_light_and_dark` |
| `Scene` | one capture: its `name`, the `App` in that state and the `scroll` to apply | same |
| `game_frame` | a synthetic I420 game frame of the given id and size for video scenes | same (guest and host scenes) |
| `ShotRenderer::render` | `render_scrolled` without scrolling | same; `tests/l10n.rs::texts_render_in_english_and_spanish` |
| `ShotRenderer::renderer` | the `iced_wgpu` renderer, for tests that build their own `UserInterface` | `tests/focus.rs::tab_reaches_every_field_in_reading_order` |
| `FocusOrder` | `ids` of the focusable fields in order and the `visited` focused index after each press | same |

## keyboard focus (`ui::focus`)

`Tab` and `Shift+Tab` walk the focusable fields in the UI's order and **wrap** past the last or the
first, as GNOME and KDE do (`iced`'s `focus_next` leaves the window without focus after the last
field). The window (`runner`) and `ShotRenderer::focus_order` use the same code, so the test proves
the real logic.

- `Focus`: an `iced` operation that counts the focusable fields (`total`) and which one has the
  focus (`focused`); `focus` runs it on a `UserInterface`.
- `move_focus(interface, renderer, backwards)`: the next or previous field; when that leaves
  nothing focused, the same step again focuses the opposite end.
- Test: `tests/focus.rs::tab_reaches_every_field_in_reading_order`.

# coroom-ui: style, style::shape, style::button, style::container, style::text, style::toggle, style::menu, style::icon, style::slider

## style

Styles for `iced` widgets with the coroom theme: `Theme` implements every widget catalog with
coroom classes (`ButtonClass`, `ContainerClass`...) and all colours come from its `Palette`. No
widget keeps the default `iced` look.

- `Theme { palette, fonts, motion, blend, fade }`: `motion` is how much components animate (the
  window sets it on each draw: the system/Appearance setting, or none while input is captured);
  `blend` is the transition in progress of the component being drawn (`crate::animate`), `None`
  outside them; `fade` is a tone change in progress of a badge or status dot
  (`crate::animate::ToneFade`): tone colours are mixed from the previous tone.
- `Blend { from, progress }`: state transition of an animated button (`crate::animate::Animated`):
  previous status and progress 0..1 (already eased). The catalog mixes both styles.
- `Fade { from, progress }`: tone change: previous tone and progress 0..1 (already eased).
- `Theme::new(mode, accent, fonts)`; `Default` = light, blue, default fonts.
- `tone(tone)`: tone colours, mixed from the previous tone while `fade` is in progress.
- `mode()`, `text_color()` (default text, for the UI `renderer::Style`), `background()` (window).
- `surface(surface)`: colour of a plane (overlay without its transparency).
- `shadow` (private): floating shadow, always offset downward and blurred, with per-mode alpha.
- `Surface`: plane something is drawn on, when it needs to know: the ring separating a seat's lamp
  is the colour behind it, and a free seat over video gets a light outline and number. `Window`,
  `Sidebar`, `Card` (default; card or list row), `Dialog` (dialog or menu), `Overlay` (bar or panel
  over video).
- `mix(from, to, t)`: linear colour mix, `t` clamped to 0..1.

## style::shape
- `seat_radius(side)`: seat silhouette: rounded back on top, nearly straight base (`tokens::seat`).
- `image_radius(radius)`: `radius` as it must be passed to an image (`iced_widget::image`) to get
  those corners. The `iced_wgpu` 0.14 image shader reads the four radii rotated half a turn
  relative to `Radius` and to rectangles (top-left gets bottom-right, and so on), so a seat with a
  photo came out upside down (straight top, round bottom). This pre-rotates it; equal radii are
  unaffected. Guarded by the pixel test `a_seat_with_a_photo_has_the_same_outline...` in
  `tests/components.rs`: if a later `iced` fixes it, that test fails and this goes away.
- `seat_ring_radius(side, gap)`: outline of what surrounds a seat at `gap` px (the speaker ring):
  the same shape with each radius grown by the gap.

## style::button
`ButtonClass`:
| variant | look |
|---|---|
| Normal (default) | tinted neutral |
| Primary | main action, accent |
| Flat | text or icon only, veil on hover |
| Link | flat with accent colour |
| Destructive | red fill |
| DestructiveFlat | flat with red text |
| DestructiveSoft | faint red fill, red text (stop sharing, kick, forget a server); the full fill is for closing the room and leaving |
| Nav { selected } | side rail entry: the chosen one has a soft accent fill (no edge stripe); others the flat veil on hover |
| Card | whole clickable card (big home cards, server rows) |
| Overlay { active } | button on the video bar; active = option on (immersive mode, panel open) |
| OverlayChoice { selected, rule } | an option or tab over the video (the controller to send, the panel's tabs): chosen, the soft fill of the accent and a `rule`-wide accent border brought to 3:1 on the dark panel, never the primary's solid fill |
| OverlayDisc | round button over an image (its progress, its cross): the room's dark at the overlay opacity, so the glyph reads on any picture |
| Swatch { color, selected } | accent colour swatch |
| Segment { selected } | segmented-picker segment; the chosen background is painted by the picker (`crate::animate::Segments` with `SegmentThumb`), which slides it |
| SegmentThumb | chosen-segment background sliding under the segments: soft accent fill and an accent rule, so it does not rely on being lighter than the group |
| Choice { selected } | exclusive option card (what to share): accent border when chosen |
| ChoiceLit { lit } | Choice that lights up when chosen: `lit` 0 (not chosen) to 1 (chosen); border lights with the accent and background takes its soft fill (chosen quality card). Does not lift: cards have no shadow |

- `cue()`: sound on press: confirm for Primary, none for segments and navigation (the screen
  change makes the sound), a "tock" otherwise.
- `lifts()`: whether it rises 1 px with a shadow on hover: filled buttons (Normal, Primary,
  Destructive, DestructiveSoft). Flat, overlay, tabs and cards only change background. On hover
  the primary glows with the accent; the offset itself is drawn by `crate::animate`.
- Catalog: blends `Blend.from` style into the current one while a transition runs.
- `button_style` (crate): surface plus hover shadow. `mix_button` (private): style between `from`
  and `to`; a background that appears or disappears fades from its own colour made transparent;
  gradients are not blended.
- Flat controls have no background of their own: hovered/pressed they get a translucent veil that
  looks the same on window, card or rail.

## style::container
`ContainerClass` and its catalog (grouped as plane / signal / overlay / seat styles; anything not
matched, i.e. `Transparent`, is the default style).
| variant | look |
|---|---|
| Transparent (default) | no background |
| Window, Sidebar | window background; side rail |
| Headerbar | window header: card tone, so it does not merge with the system title bar (KDE paints it the sidebar grey) |
| Card | fill and thin rule, no shadow (shadows are for floating things) |
| CardAccent | highlighted card with accent border (an incoming invitation) |
| Ticket | a card with body and stub (`crate::widget::ticket`) |
| CodeCell { radius } | signage cell of one room-code character (`crate::widget::code_cells`) |
| Dialog | modal dialog |
| Banner(tone), Badge(tone) | inline banner; status badge |
| Toast | toast |
| Scrim(shown) | veil behind a dialog with its fade-in progress 0..1 |
| Overlay | bar or panel over video |
| Video | video background |
| VideoCover(left) | video background over the image with its remaining fade (1 covers, 0 invisible): the image appears from the background |
| VideoFocus | video border marked with the accent (keyboard and mouse go to the room), no fill |
| Code | monospace block (fingerprints, diagnostics) |
| Skeleton | loading skeleton block |
| DropTarget | where a dragged file can be dropped: the soft accent fill at 92 % over what it covers (`crate::widget::drop_target` draws its dashed outline) |
| Seat { background, text, side } | occupied seat: person colour with initials, in the seat silhouette |
| SeatEmpty { side, on } | free seat: same outline unfilled with its number; over video outline and number are light |
| SeatRing { tone, side, gap } | ring around a seat (speaker, success tone) with the same silhouette; `gap` = seat to outer ring edge |
| SeatLamp { tone, on } | seat status lamp: tone dot with a ring of the background colour |
| AvatarRing(tone) | round tone ring without fill (heartbeat of the "live" dot) |
| Dot(tone) | status dot |
| Keycap | shortcut key label |
| Segmented | segmented picker group |
| OverlayPill | pill over video (room latency indicator) |
| OverlaySegmented | segmented group over video (room panel tabs) |
| Counter | unread counter (accent, round) on top of a button |
| OverlayBadge(tone) | tone badge over video (connection level in the room bar): translucent solid, same in light and dark |
| Step { done } | completed (green) or pending step bar |
| BarSegment { alternate } | piece of a proportional bar (latency per stage): accent, softer on alternate pieces |
| CardLive { live, glow } | card of what is leaving this machine (the "live" stream): border turns pilot red with `live` (1 while sharing, fades to 0 when stopping) and glows with `glow` (1 at start, 0 at rest: glows once then stays still, no shadow) |
| LiveTag { glow } | "live" tag with the streaming time: full pilot red (darkened just enough for light text with AA), with the start glow |

## style::text
- `TextClass`: `Inherit` (default; container colour), `Primary`, `Secondary`, `Disabled`, `Accent`,
  `Tone(tone)` (on normal backgrounds), `Overlay`, `OverlaySecondary`, `Custom(Color)` (a colour
  of a specific palette: the dark palette's tone or accent over video while the window is light).
- `InputClass`: `Normal` (default), `Invalid` (validation error). A field has no fill of its own
  (card colour): its border tells where it is and shows by itself at rest. Focused: thicker accent
  ring; invalid: error ring; hovered: secondary-text border. Placeholder is fainter than the
  value; in a disabled field it is not painted (the value already uses the faintest AA colour, so
  the example would read as typed text, and an example of what to type says nothing where you
  cannot type).

## style::toggle
- Toggler: the knob is the lightest part in both modes; when on, if the accent is so light the knob
  would not show (< 3:1), it uses the on-accent text colour; disabled-on knob is adjusted against
  the soft accent fill (close to the knob grey with very light accents). Off: filled grey track;
  on: accent. Disabled is not "off": the track empties and keeps its outline (with the soft accent
  fill if it was on), so it shows it is there, in which position, and that it does not respond.
- Checkbox: accent fill when checked (hover variant on hover), card fill with 2 px secondary
  border when unchecked, radius 6.

## style::menu
Scrollable (scroller alpha 0.35 / 0.6 hovered / 0.8 dragged, pill radius, no rail background,
auto-scroll button on dialog colour), dropdown menu (dialog background, highlight on the selected
option, floating shadow) and pick list: like fields, a border visible by itself at rest (the fill
barely departs from the card), stronger on hover and the accent ring when open.

## style::icon
- `SvgClass` (monochrome icons tinted): `Text` (default), `Secondary`, `Accent`, `OnAccent`
  (primary button), `OnDestructive`, `Tone(tone)`, `Overlay`, `OverlaySecondary` (a disabled
  control over the video), `OverlayTone(tone)` (the tone's solid brought to 3:1 on the dark panel
  over a white video and on a toast, in both modes), `Disabled` (the icon of a disabled control, in `text-disabled`).
- Rule: border colour, full fill.
- `ProgressClass`: `Accent` (default, filled in `focus`) or `Tone(tone)` (the tone's solid); the
  track is empty with a 1 px `outline` rule and a pill radius. Rule and fill are brought to 3:1
  against the window, card, dialog and every notice's soft background, so the length and the
  filled part both show wherever the bar sits.

## style::slider
- `SliderClass`: `Accent` (default; on window or card: accent rail, button-like handle),
  `Overlay` (on the panel/bar over video, always dark), `AccentMuted`, `OverlayMuted` (muted: the
  filled part dims, value kept). `muted(flag)` returns the same class muted or not.
- Filled part, remaining part and handle: the empty track and the handle show by themselves (3:1
  with their plane): the handle is what you drag and must not be confused with the background.
  Muted, the filled part dims but stays distinct from the remaining part. Hovered or dragged, a
  ring highlights the handle.
- `OVERLAY_TRACK` = 0.45: alpha of the empty track over video (light text on the dark panel): 3:1
  with the panel whether the frame below is light or dark.

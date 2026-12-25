# coroom-ui: tests

## tests (integration)

### tests/components
All components build with any theme (the `apps/desktop` screenshots, `tests/shots.rs`, really draw them).
- `every_component_builds_in_both_modes_and_any_accent`: gallery of > 55 components in light/dark × Blue/Orange/Slate.
- `seat_style`: the seat is the people silhouette: rounded back on top (42 % of the side), nearly straight base
  (18 %). Taken: the person's colour, no shadow; free: outline only, same radius, `seat::OUTLINE` width. The talking
  ring follows the silhouette at `RING_PADDING`. The lamp: the tone colour with a rim (`seat::LAMP_GAP`) of the
  plane behind.
- `shadows`: cards are tonal (fill and thin 1 px fillet, no shadow at rest); shadows are for what floats (dialog,
  toast), always with offset and blur. The chosen rail destination is a soft accent fill with no stripe or border;
  others have no background until hovered. Non-floating planes cast no shadow even pressed or chosen.
- `seat_plan`, `icons`: seat-plan, speaker-row, avatar level and colour rules; every icon is a tintable Lucide SVG
  (`currentColor`); live tag is green, later is grey.
- `pixels` / `seat_pixels`: headless renderer (in containers, `lavapipe`); `None` and the pixel test is skipped, like
  the app screenshots, when there is no graphics adapter or the build has no `wgpu` backend (enabled by
  `coroom-render`: with `cargo test -p coroom-ui` alone they are missing and `wgpu` aborts creating the instance; with
  `--workspace`, as in CI, or adding `-p coroom-render`, they are there). `block_on` polls without an executor
  (opening the adapter does not wait on anything). Masks: distance from the top-left background pixel in the most
  changed channel; filled mask counts pixels at least half covered by the fill (so edge anti-aliasing, different
  for rectangles and images, does not count).
  - A seat with a photo has the same outline as one with initials. iced_wgpu's image shader reads the radii rotated
    half a turn and the photo came out upside down: `image_radius` compensates. Tolerance covers the half-pixel
    anti-aliasing difference between the rectangle and image shaders; an upside-down seat differs by over a hundred
    pixels per corner.
  - The vacant seat is only a seat outline: same size and silhouette as a free one, no number or anything inside.

### tests/contrast
AA contrast (WCAG 2.x) between every text and every background it can sit on, in light and dark, with GNOME accents
and a sample of arbitrary accents (KDE or Windows can give any, including colourless, near-white or near-black).
Planes are accent-tinted, so each accent gives different backgrounds: the rail, the chosen fill and the hover veil
are checked too.
- Text, secondary, accent and tone texts on window/card/sidebar/dialog, on accent fills and on hover veils; primary
  text under the denser pressed veil; disabled text; on-accent and destructive buttons; notices; overlay bars over a
  white or black frame (worst case); toast; focus ring and error border (graphics, 3:1); status lamps (3:1 with the
  card); seat initials.
- Neutrals take the accent (no pure grey), the rail more than the window and darker in both modes; the chosen rail
  item is an accent fill, not grey; card is the lightest plane, dialog not below it; card fillet low contrast but
  visible (1.15–1.6); what floats over video is the room's dark in both modes. Default-blue palette values are the
  palette contract (`#3584e4` accent, etc.).
- Over a white or black image: the cross and the progress of a round button (3:1); on the drop target, its text (AA)
  and icon (3:1).
- Status lamps are told apart (live is not the error red; green, amber distinct; error is crimson).
- Controls that draw without explanatory text are visible on their own (3:1, WCAG 1.4.11) in both modes with any
  accent: slider handle and empty rail, chosen segment, off or disabled switch, ticket dashes; placeholders read
  (AA) but weigh much less than the value (value ≥ 2× placeholder contrast) and are not painted when disabled; field
  borders 3:1 at rest/hover/disabled, focus ring is the accent and thicker, error border in the error colour and
  thicker; same for the multi-line editor and the select.

### tests/no_fixed_colors
No fixed colour outside the theme (`crates/ui/src/theme.rs`; fixed colours live there as named DAY_*/NIGHT_* constants, and theme submodules only use those names): neither in the
design system nor in the app interface (`apps/desktop/src/ui`). Every colour comes from the theme palette, so
light/dark, the system accent and AA contrast hold everywhere. Comment lines, `#[cfg(test)]` tails and sibling test
modules (`tests.rs`, `tests/` dirs) are skipped, since tests write colours to check the palette.

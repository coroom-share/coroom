# coroom-ui: beak

## beak

The pointer that joins a button to the options panel it opens, so it shows where the options come
from (`docs/development/design-components.md`, "Option buttons and their panel"). Every drop-down
(`select`, `select_fixed`, `menu`, and any `pick_list` wrapped in `release_to_pick`) gets it from
`release`; a screen that builds its own panel under a button wraps it in `with_beak`.

- `Beak { tip, base, half_width }`: the triangle. `tip` touches the button; `base` is the panel
  edge it stands on. `points_up()` (panel below the button), `bounds()`.
- `offset(anchor, panel) -> Vector`: how far to move a panel laid out against its button
  (`anchor`) to leave the beak's height (`tokens::beak::HEIGHT`) between them: down when it is
  below, up when above, rounded so the panel edge lands on a whole pixel.
- `place(anchor, panel, corner) -> Beak`: the beak of a panel already moved: tip under the button's
  centre, kept `corner + HALF_WIDTH` away from the panel's sides (clear of the rounded corners), or
  centred on a panel too narrow for that.
- `draw(renderer, beak, fill, border, width)`: one-pixel rows from the tip, each in three parts
  (border, fill, border) that never overlap, so a translucent fill does not double up; the border
  is as thick as the panel's measured along the slant. With an opaque fill a strip of fill also
  covers the panel's own border under the beak's base, so beak and panel read as one shape.
  Colours come from the panel's style (the menu or the container class), never fixed.

## beak::widget

- `WithBeak<'a, Message>` / `with_beak(panel, class, from_right)`: lays `panel` out
  `tokens::beak::HEIGHT` below its own top and draws an up-pointing beak above it in the colours of
  the container `class`, its tip `from_right` from the panel's right edge (the centre of the button
  it hangs from, for panels aligned with the right of their button). Events, operations and
  overlays go to the panel. `From<WithBeak> for Element`.

## tests

- `tests/beak.rs`: a panel below its button moves down by the beak's height and the beak's tip sits
  at the button's bottom under its centre; one above moves up and points down; the panel lands on a
  whole pixel; the tip keeps clear of the rounded corners and centres on a narrow panel.

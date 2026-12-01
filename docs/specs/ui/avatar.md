# coroom-ui: avatar, avatar::plan, avatar::row, avatar::speakers

## avatar

Seats: the coroom avatar. Each person is a seat (rounded back at the top, nearly straight base) with their photo or,
without one, their initials on a colour stable for their name (`widget::avatar`).

The application decodes each avatar once and gives `AvatarImage` several copies, each halved (256, 128, 64 and
32 px): the smallest one that covers the on-screen size on a HiDPI factor-2 screen is drawn, so a 24 px row does
not downscale a 256 px image in one go (linear filtering without mipmaps leaves jagged edges).

- `AvatarImage`: avatar image as copies of decreasing side (stored as the largest plus the smaller ones, so it is
  never empty).
  - `from_rgba_levels(Vec<(side, RGBA pixels)>)`: largest to smallest, square. `None` if empty or any copy is not
    `side² × 4` bytes.
  - `side()`: side of the largest copy.
  - `for_side(side)`: the copy to draw at `side` logical pixels: the smallest with at least twice the side, or the
    largest if none is big enough.
- `avatar_with(theme, name, picture, side)`: the photo clipped to the seat silhouette (`image_radius(seat_radius)`)
  if any, else the initials in the person's colour.
- `RING_PADDING = 3.0`: room for the talking ring around the seat: 2 px border plus 1 px of air.
- `ringed(..., talking)`: `avatar_with` inside the talking ring (seat silhouette, `Tone::Success`) when `talking`;
  otherwise in the same room without ring, so the row does not move when someone starts talking.
- `seat_lamp(theme, name, picture, side, lamp, on)`: `avatar_with` plus the status lamp: a dot of tone `lamp` at the
  bottom-right corner, separated from the seat by a rim of the colour of the plane `on` behind it (a card, the
  rail, a panel over the video). Green ("go") means connected or direct link; amber, relay or connecting; neutral,
  disconnected. With `None` there is no lamp, but the seat takes the same space and keeps its place in the tree:
  lighting it moves nothing. The lamp changes tone with a fade (`animate::ToneFade`). Lamp box side:
  `seat::lamp(side) + 2 * seat::LAMP_GAP`.
- `ringed_lamp(..., talking, lamp, on)`: `seat_lamp` inside the talking ring: a room member's seat with its link
  lamp and the green ring while talking.

## avatar::plan

- `Seated<'a>`: who sits in a `seat_row` seat: `name` (display name), `picture` (if any and already arrived), `lamp`
  (link or status lamp, if there is something to say), `talking` (green ring). `new(name)` = no photo, lamp or ring;
  builders `picture`, `lamp`, `talking`.
- `SeatNames`: where each name is read: `Hidden` (nowhere: they are already in a list beside), `Tooltip` (default,
  on hover), `Below` (under the seat, one line with "…" if it does not fit).
- `SeatRow`: row options: `side` (seat side, default `seat::ROW`), `min` (minimum seats; unoccupied ones are shown
  free, outlined with their number; default `seat::ROW_MIN`), `max` (maximum people seats; if there are more, the
  last says how many are missing, "+3"; default `usize::MAX`), `names`, `on` (plane behind the row).
  `overlay()`: compact row over the video (guest room panel): `seat::ROW_SMALL`, `Surface::Overlay`. Builders
  `side`, `min`, `max`, `names`, `on`.
- `SeatPlan { shown, more, free }`: people with their own seat (the first ones); people who do not fit and share the
  last seat ("+N", 0 if all fit); free seats after the taken ones. `seats()` = all seats; `free_numbers()` = numbers
  of the free seats (seats counted from 1).
- `seat_plan(people, min, max)`: everyone gets a seat if they fit; otherwise `max - 1` and the last seat for the rest
  (never "+1" for someone who would fit in that seat). Then free seats up to `min`; the "+N" seat counts toward
  `min` and free seats are numbered after it. `max` is clamped to at least 1, so a row always has room to say how
  many there are. With `min = 0` no free seats are drawn (in someone else's room the seat count is unknown).

## avatar::row

- `seat_row(theme, people, options)`: a room's seat row: `people` in order (host first), each in their seat with
  colour or photo, link lamp and the green ring while talking; then free outlined seats with their number up to
  `options.min`. Names go where `options.names` says. Never overflows: wraps to another line if it does not fit;
  with `options.max`, the extra people are counted in a last seat ("+3", tooltip lists their names joined by ", ").
  Every seat always takes the same space (with or without ring or lamp), so nothing moves when someone talks or
  their link changes. Each seat sits in a slot of equal width (`max(seat::LABEL, side + 2*RING_PADDING)` with names
  below, else `side + 2*RING_PADDING`), name below in caption size, secondary colour (overlay secondary over video).
  Spacing `space::XS`, inner spacing `space::XXS`.

## avatar::speakers

- `Speaker<'a> { name, picture }`: one person of the who-is-talking indicator.
- `SPEAKERS_MAX_ROWS = 4` (including the "and N more" row); `SPEAKER_AVATAR = 22.0` seat side;
  `SPEAKER_NAME_MAX = 24` characters per name (rest "…").
- `speaker_rows(count, max) -> (shown, rest)`: everyone if they fit; otherwise `max - 1` rows and the last one for
  the rest.
- `speakers(theme, people, more)`: the indicator over the video: one row per person in the given order (whoever
  started first), seat ringed with the talking colour and the name; beyond `SPEAKERS_MAX_ROWS`, the last row shows
  an outlined seat with "+N" and `more(n)`. `None` if nobody talks. Overlay container, padding `[6, 12]`.

# coroom-ui: tokens, tokens::space, tokens::radius, tokens::text, tokens::size, tokens::seat, tokens::sign, tokens::ticket, tokens::beak, tokens::motion

## tokens

Design tokens: spacing, radii, type, sizes and motion. Values follow GNOME (libadwaita) so the app
feels native: spacing in multiples of 4, radii 8 (controls), 12 (cards), 16 (dialogs), and the
libadwaita title/body type scale. coroom-specific: the seat (`seat`, the silhouette of people) and
signage (`sign`, room codes, each character in its own cell). Colours are not here: see `theme`.

## tokens::space
Spacing in logical pixels: `XXS` 4, `XS` 8, `S` 12, `M` 16, `L` 24, `XL` 32. `SCALE` is the full
scale, ascending.

## tokens::radius
| const | value | use |
|---|---|---|
| `CONTROL` | 8 | buttons, fields, switches, pickers |
| `CARD` | 12 | cards, grouped rows, banners |
| `DIALOG` | 16 | dialogs, floating panels |
| `PILL` | 999 | badges, status dots (half the height always suffices) |
| `CELL` | 6 | small signage cell, key caps |

Test: `tokens::radii_and_type_follow_the_contract`.

## tokens::text
Sizes in logical px (weights come from `font`): `TITLE` 26 (page title, 600), `HEADING` 18
(section heading, 600), `BODY` 14 (400), `SECONDARY` 13 (400), `CAPTION` 12 (captions, key caps),
`CODE` 40 (room code written inline; in cells see `sign`), `DISPLAY` 48 (highlighted figure: RTT of
the quality estimate).

## tokens::size
`SIDEBAR` 232 (sidebar width), `CONTENT` 880 (max page content width), `NARROW` 440 (sign-in cards
and dialogs), `CONTROL` 36 (button/field height), `ICON` 16 (icons in buttons and rows),
`ICON_LARGE` 32 (home cards, empty states), `AVATAR` 36 (seat in list rows), `DOT` 8 (status badge
dot), `STATS_PANEL` 340 (stats panel over video), `VIDEO_BAR` 52 (video top bar height).

## tokens::seat
The seat: the silhouette of people across the app. Rounded back on top, nearly straight base,
everything proportional to the side so it reads the same at 20 px and 72 px.
- `BACK` 0.42, `BASE` 0.18: top and bottom corner radii as a fraction of the side.
- `INITIALS` 0.4, `NUMBER` 0.36: initials size / free-seat number size as fraction of the side.
- `OUTLINE` 1.5: outline width of a free seat.
- `LAMP` 0.28 status lamp diameter as fraction of the side, never below `LAMP_MIN` 8 so it shows on
  small seats; `LAMP_GAP` 2: ring of background colour separating the lamp from the seat.
- `ROW` 44 (seats in a room row), `ROW_SMALL` 32 (compact row: panel over video, a ticket),
  `ROW_MIN` 4 (a room row shows at least 4 seats; missing ones are free), `LABEL` 68 (slot width
  when the name goes underneath).
- `radii(side) -> (top, bottom)`; `lamp(side)` = `round(side * LAMP).max(LAMP_MIN)`.
- Invariants (tests): back > 2 * base and back < side / 2 (neither circle nor pill); lamp plus
  2 * gap <= 0.62 * side (lamp fits in the corner without covering initials).

## tokens::sign
Signage: room codes, each character in a fixed-width cell, grouped by three (`GROUP` = 3).
`Cell { width, height, text, gap, group_gap, radius }`. `LARGE` (open room code): 40x52, text 30,
gap 4, group gap 16, radius CONTROL. `SMALL` (code inside an invitation): 20x26, text 15, gap 2,
group gap 8, radius CELL. Cells are taller than wide, group gap >= 3 * gap, LARGE = 2 * SMALL, and a
six-character large code fits in NARROW minus 2 * L.

## tokens::ticket
The ticket container: body and stub separated by a dotted rule. `DOT` 2 (dot diameter), `PITCH` 6
(distance from one dot start to the next).

## tokens::beak
The pointer joining an option button to its panel (`crate::beak`). `HEIGHT` 8 (also the gap between
button and panel), `HALF_WIDTH` 8 (a right-angled tip).

## tokens::motion
Short animations that start fast and settle softly; none blocks input (nothing waits for an
animation to finish before accepting a click). Curves and system preferences (reduced motion,
duration factor) are applied by `crate::motion`.
| const | value | use |
|---|---|---|
| `HOVER` | 90 ms | colour/background on hover (linear) |
| `PRESS` | 60 ms | button sinking on press (returns with a spring) |
| `QUICK` | 140 ms | press, switches, badges (ease-out-expo) |
| `PANEL` | 200 ms | panels, dropdowns, toasts, dialogs, expanding rows (ease-out-expo; spring on switches and toasts) |
| `SCREEN` | 260 ms | screen change: new one slides in by SLIDE and fades in (ease-out-expo) |
| `MOMENT` | 420 ms | moments (open room, join, hand over), staggered (ease-out-expo) |
| `EXIT_PERCENT` | 70 | exit duration as % of the entry (ease-in-out): everything leaves faster than it came |
| `STAGGER` | 30 ms | between blocks of a screen and list items |
| `STAGGER_MENU` | 15 ms | between dropdown options |
| `SLIDE` | 36 px | screen slide distance |
| `PRESS_SCALE` | 0.96 | scale of a pressed button |
| `TOAST` | 4 s | toast on-screen time |
| `BAR_HIDE` | 2.5 s | video bar auto-hide without mouse movement |

Test: `tokens::motion_follows_the_contract`.

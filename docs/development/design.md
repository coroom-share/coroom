# Design

The visual system as it is in the code. Sources: `crates/ui/src` for the desktop (`theme.rs` is the
only file with fixed colors, guarded by `tests/no_fixed_colors.rs`; sizes in `tokens.rs`) and
`packaging/android/app/src/main/kotlin/coroom/android/ui` for the Android guest. Values are in
[`design-tokens.md`](design-tokens.md); components, motion and do's and don'ts in
[`design-components.md`](design-components.md). What this guide settles is not asked again; what it
does not settle is decided with a sketch and written here.

## North star: "the room"

Coroom is a room: a screen, some seats and a code on a ticket. The window takes the room's lights
from the system accent color: light mode is the lobby, dark mode the dimmed room, and neither uses a
pure gray. People are seats, states are the room's lamps, and codes are signage. Everything else is
a well-made GNOME or KDE desktop app: cards with a thin rule, grouped lists, an adaptive side rail,
the system font.

Density is that of a work app: 36 px controls, 14 px body text, spacing in multiples of 4. The UI
does not decorate: color says state or identity, motion says something changed, and during a game
everything floating over the video gets out of the way by itself. It avoids the two usual looks of
the category: the dark neon "gamer" lobby and the gray toolkit window with a single accent color.

Key traits:
- Neutrals carry the tint of the system accent; the rail is the most tinted plane.
- All text meets AA contrast (4.5:1) with any accent; what is drawn only with a line, 3:1. The
  theme adjusts colors until they comply; the `crates/ui` tests walk every combination.
- People are always drawn with the seat silhouette, never a circle.
- Three lamps with one meaning each: green (good, direct), amber (relay, warning), red live light
  (something is being shared).
- Room codes go in fixed-width cells, semibold, in groups of three.
- Cards have no shadow: shadow is for what floats.
- Short motion (60 to 420 ms), exits at 70 % of the entry, and nothing waits for an animation to
  accept a click.

## Colors

A computed palette: one accent, neutrals tinted by it, three lamps and eight seat upholsteries.

- **System accent** (`accent-base`): from the `Settings` portal on Linux or the registry on Windows,
  any value; GNOME blue by default. Never used as is.
- **Accent as background** (`accent-bg`, `accent-bg-hover`, `on-accent`): the primary button, a
  switch that is on, a checked box, the unread counter. The text on top is white or near-black,
  whichever contrasts more (near-black with the default blue).
- **Accent as text** (`accent-text`): links, highlighted flat buttons, the icon of the selected
  rail destination.
- **Focus** (`focus`): the 2 px border of the focused field, the rule of the selected segment, the
  border of the chosen option.
- **Soft accent fills** (`selected` on the rail, `highlight` on cards and dialogs): the selected
  destination, the hovered menu option, signage cells, the highlighted ticket.
- **Lamps**, four colors per tone (solid for dots and borders, text on normal planes, soft
  background for notices and badges, text on that background): green `success-*` (connected,
  direct link, step done, the speaking ring); amber `warning-*` (relay, fair quality, connecting,
  warnings); red live light `live-*` (only says something is leaving this machine: a dot with its
  text, the live label with the elapsed time, the border of the sharing card; never a warning or an
  error); error red `error-*` and `destructive-bg` (validation, failures, destructive actions; a red
  distinct from the live light, checked by a test); `info-*` (the accent as a tone); `neutral-*`
  (disconnected, room closed).
- **Seat upholsteries** (`seat-1` to `seat-8`): eight colors of equal luminance, all with white
  text in AA. Each person gets a stable one from their name (FNV-1a), the same everywhere and in
  both modes. Identity only: never state or permission.
- **Neutrals**: `window` (page background); `sidebar` (the most tinted plane: darker than the
  content in light mode, the darkest plane in dark mode); `card` and `dialog` (the lightest; in dark
  mode each closer plane has more light: card, then dialog, then button); four text levels (`text`,
  `text-secondary`, `text-disabled`, `placeholder`; disabled also meets AA, so the reason something
  is disabled stays readable); lines (`border`, `border-strong`, `outline`); over the video
  (`overlay` at 86 %, `overlay-text`, `overlay-text-secondary`, `video-backdrop`), the same in both
  modes.

### The recipe

With accent `A` (linear sRGB mixes; "ink" is `A` brought to 3:1 against white in light mode, or
against `#151518` in dark mode):

| Plane | Light | Dark |
|---|---|---|
| Window | `#f7f7f8` + 3 % ink | `#151518` + 6 % ink |
| Rail | `#ececee` + 10 % | `#0a0a0c` + 8 % |
| Card | white | window + 6 % white |
| Dialog | white | window + 10 % white |
| Normal button | `#e7e7eb` + 5 % | window + 13 % white (17 % hovered, 21 % pressed) |
| Text | `#1f2126` + 4 % | `#f5f5f7` + 2 % |
| Secondary text | text + 30 % window | text + 28 % window |
| Rule | `#e0e0e5` + 6 % | window + 12 % white |
| Strong outline | `#b0b2ba` + 10 % | window + 28 % white |
| Selected on the rail | rail + 16 % ink | rail + 24 % |
| Soft fill | card + 12 % ink | dialog + 20 % |
| Soft background of a tone | solid + 86 % card | solid + 78 % card |
| Hover / pressed veil | text at 7 % / 12 % | text at 8 % / 14 % |
| Dialog scrim | night rail at 36 % | black at 55 % |

After mixing, each text color moves toward black or white in 2 % steps until it reaches 4.5:1
against every plane it can sit on; lamp solids and `outline`, 3:1. Soft fills are toned down if the
text on them would not read.

On Android 12 and later the scheme is the system's dynamic color (Material 3). Earlier versions use
a fallback scheme from the icon blue with every neutral tinted by it. What Material has no role for
(lamps, video backdrops, seat colors) has fixed values per mode. The navigation plane is the most
tinted. The room is always dark.

### Rules
- **Lights**: no neutral is pure gray; all come from mixing a neutral with the system accent. A new
  color goes into the palette in `theme.rs` with its recipe, never into a screen.
- **Live light**: live red only says something is being shared. Never in an inline notice or an
  error, and error red never says "live".
- **One lamp, one meaning**: green is connected or direct; amber is relay or fair quality. The
  state is also always said in words ("Direct", "Relay", "14 ms").
- **AA with any accent**: no text color is fixed by hand against a background; it is requested
  from the palette, which adjusts it. The same holds for a yellow accent as for a slate one.

## Typography

The desktop font (GNOME's `font-name` through the portal); otherwise the first installed of Adwaita
Sans, Cantarell, Inter, Noto Sans, Segoe UI Variable Text, Segoe UI and Ubuntu; otherwise the
embedded Inter (Regular and SemiBold, Latin subset). Monospace only for technical data
(fingerprints, safety numbers, addresses, diagnostics): the first installed of Adwaita Mono, Source
Code Pro, Noto Sans Mono, JetBrains Mono, Cascadia Mono, Consolas, DejaVu Sans Mono and Liberation
Mono.

One family in two weights, 400 and 600; hierarchy comes from size and weight. Display (48 px) is a
headline number such as the RTT of the quality estimate; title (26 px), one per screen; heading
(18 px) for a section; body (14 px) and body strong (row and card titles, all button text);
secondary (13 px) for subtitles and help; caption (12 px) for footers, the name under a seat and
key labels; badge (12 px, 600); signage (30 px large cell, 15 px small cell). On Android, the
Material 3 scale as is (system Roboto in `sp`), headlines and `titleLarge`/`titleSmall` semibold,
tabular figures on pills and numbers. On the desktop, `iced` cannot ask for tabular figures:
`ui::figure` reserves the width of its samples written with every digit from 0 to 9, since with
proportional digits the widest is not always 8 (in Inter it is 4).

- **Signage**: a room code is never written inline or in monospace: each character in its own
  fixed-width cell, uppercase, semibold, in groups of three with a wider gap between groups.
- **Two weights**: only 400 and 600. No italics, no small caps, no third weight.
- **Nothing dances**: a changing value (a latency, a countdown) sits in a slot as wide as its
  widest variant.

## Layout

A GNOME app frame: a navigation rail on the left, a header with the page title and, on the right,
the server pill with its latency; below, the scrolling page.

- **Adaptive rail**: 60 px folded (icons only, the name on hover), 200 px unfolded with names, from
  a 1312 px wide window. The brand on top; settings and your seat at the bottom. Each destination is
  a 44 px target. The width is fixed in each mode: nothing on the rail moves the page.
- **Page**: centered content up to 880 px, 24 px margins top and bottom and 32 px on the sides.
  Sign-in cards and dialogs are 440 px.
- **Spacing**: 4, 8, 12, 16, 24, 32 px. Usually 8 between an icon and its text, 12 between row
  items, 16 card padding, 24 dialog padding.
- **Controls**: 36 px high; 16 px icons in buttons and rows, 32 px in empty states; list rows with
  10 px vertical and 16 px horizontal padding.
- **Equal rows**: cards in one row are as tall as the tallest.
- **Nothing jumps**: what can appear or disappear (a lamp, a ring, a status icon) has its space
  reserved.
- **Over the video**: a 52 px top bar that hides after 2.5 s without mouse movement.
- **Side panel**: 340 px, beside the video; over it only when the video would get narrower than
  640 px.
- **Android**: bottom navigation bar or rail by width, 48 dp touch targets; the seat row scrolls
  horizontally when it does not fit.

## Depth and shape

Depth is told with planes, not shadows: in light mode the tinted window sits behind white cards; in
dark mode each closer plane carries more light. Cards, tickets and rows have a 1 px rule and no
shadow. Only what floats over something else (dialog, menu, toast) or responds to the pointer has a
shadow; all fall downward and are blurred.

Radii: 6 px (small signage cell, key label), 8 px (controls, menus, large signage cell), 12 px
(cards, tickets, notices, toasts), 16 px (dialogs) and pill (badges, dots, switches, the latency
pill). Lines: 1 px rule on cards; 1.5 px on the highlighted ticket and the live card; 2 px for
focus, the chosen option and a field with an error. Android uses Material radii with its own values
(6, 10, 14, 20 and 28 dp).

- **The seat**: a square with the back rounded on top (42 % of the side) and a nearly straight base
  (18 %), in proportion to the side so it reads the same at 20 px as at 72. Initials are 40 % of
  the side; a free seat's number, 36 %. The status lamp sits bottom right: 28 % of the side, at
  least 8 px, separated by a 2 px rule of the plane behind. A free seat is the same outline unfilled
  with a 1.5 px line. The speaking ring repeats the silhouette 3 px out, 2 px thick, in green.
  Sides: 44 px in a room row, 36 px in a list, 32 px over the video; with the name below, each seat
  takes a 68 px slot. A person is always a seat: their photo cut to the silhouette or their
  initials on their color. No round avatars.
- **The perforation**: the line between a ticket's body and its stub: 2 px dots every 6 px, whole
  and vertically centered, in `outline`.

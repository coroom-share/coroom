# Design components

Components, motion and do's and don'ts of the visual system. Principles and colors are in
[`design.md`](design.md); values in [`design-tokens.md`](design-tokens.md).

## Buttons

36 px high, 14 px semibold text, 8 px radius, 8 × 16 px padding, an optional 16 px icon first.

- **Primary**: accent background, for the action the view exists for (see "One per view").
- **Normal**: the tinted neutral (`button`); darker on hover and more when pressed.
- **Flat and link**: no background; the translucent veil on hover. A link has accent text.
- **Destructive**: filled (red, white text) only to close the room and leave; soft (faint red
  background, red text) to stop sharing, kick someone or forget a server; flat (red text only)
  inside menus and rows.
- **States**: filled buttons rise 1 px with a shadow on hover and sink to 96 % when pressed (60 ms,
  back with a spring). Disabled: `button` background and `text-disabled` text.
- **Over the video**: transparent with light text; light text at 18 % on hover; accent background
  when active.

### One per view

A view shows at most one primary button at a time, the action it exists for; every other button,
in cards, rows, tickets or banners, is normal, flat or a link. Home: Share ("Back to the room" while
visiting). Friends: "Send request" while the add-friend form is open, otherwise none ("Add friend",
"Accept" and "Ask to join" are normal). Add server: "Check", or the step that follows it ("Trust",
"Continue", or the banner's update action when the versions do not match). A dialog is its own view
and has its own primary. Highlighting something that needs an answer now is the ticket's job (see
"The ticket"), not a second primary.

### Option buttons and their panel

Every button that opens a list of options (a select, a menu button, "Choose", "Change", "Add") has
a beak: a small triangle in the panel's own fill and border, its tip at the button and under its
centre, joining the button to the panel so it is clear where the options come from. The panel
leaves the beak's height (8 px, 16 px wide) between itself and the button, pointing up when it opens
below and down when it opens above, and the beak stays clear of the panel's rounded corners. All
drop-downs get it from `coroom_ui::release`; a panel a screen builds under a button wraps itself in
`coroom_ui::beak::with_beak`.

## Chips

- **Status badge**: a pill with the tone's soft background, an 8 px dot in the solid color and
  12 px semibold text; 3 × 10 px padding. Over the video, the solid at 22 % with light text. The
  variant with a number never changes width.
- **Live label**: a pill filled with the live red, white text, with the elapsed sharing time.
- **Segmented selector**: a group on `button` with an 8 px radius; the chosen segment has the soft
  accent fill and a 1 px accent rule and slides to the new one. Its text is semibold, and every
  segment is always as wide as its semibold text.

## Cards and containers

- **Card**: `card` background, 1 px rule, 12 px radius, 16 px padding, no shadow.
- **Clickable card**: the same; on hover `card-hover` with the strong outline.
- **Exclusive option**: a card with a 2 px border; the chosen one has a `focus` border and the soft
  fill.
- **Live card**: the border turns live red (1.5 px) while sharing.
- **Grouped list**: rows inside a card with separators (GNOME's `boxed-list`).
- **Inline notice**: the tone's soft background, its text color, a border of the solid at 35 %,
  12 px radius. Tones: info, success, warning, error. Never live.
- **Dialog**: 440 px, `dialog` background, 16 px radius, 24 px padding, over a scrim. Enters rising
  in 200 ms.
- **Toast**: the room's dark at 96 % with light text, 12 px radius, bottom right; lasts 4 s.

## Inputs and fields

- **Field**: `card` background, 1 px rule, 8 px radius, 36 px high; strong outline on hover.
- **Focus**: 2 px `focus` border. Selection is the accent at 35 %.
- **Error**: 2 px error-red border and the reason below, translated and with its cause.
- **Disabled**: `button` background and `text-disabled` text.
- **Switch**: off, a track filled in `outline`; on, the accent. Disabled is not "off": the track
  empties and keeps its 1.5 px outline.
- **Slider**: 4 px track, round 9 px radius thumb, value written on the right.
- **Checkbox**: 6 px radius; accent background when checked.

## Navigation

The rail sits on the `sidebar` plane. Each destination is a 20 px icon in a 44 px target (with its
name beside it when unfolded). The selected one has the `selected` fill with an 8 px radius, no edge
stripe, and the icon in accent; its background slides to the new one with a spring. The others get
the veil on hover. Counters go in a small mark on the icon's corner. The window header has the card
background, the page title and the server pill.

## The seat row

The signature of the system. Wherever there is a room, its members show as a row of seats: the
host first, occupied seats with each person's color or photo and the lamp of their link (green:
direct; amber: relay), and the green ring while someone speaks. If they do not all fit, the last
one says how many are missing ("+3").

Free seats, outlined and numbered, appear only in your own room as host, up to four: there they
mean "you can invite". A guest does not know the capacity and only sees who is there; while joining,
their place is an outlined seat without a number. The name goes below (one line, with "…" if it
does not fit), in a tooltip, or nowhere if it is already in a list beside it. When someone joins,
their seat lights up; the lamp changes tone with a fade.

On Android the row is the same idea with other sizes: 44 dp seats 8 dp apart, no free seats, one
initial instead of two, a lamp of 30 % of the side (at least 12 dp) and a 220 ms fade when taken.

## The ticket

A card with the body on the left (who invites and to which room, or the field to type a code), the
vertical perforation, and the stub on the right with the action ("Join", "Copy"). It is a card like
the others: the perforation is the only difference. Body and stub have 12 × 16 px padding. The
highlighted variant, with the soft fill and a 1.5 px accent border, is for the one that needs an
answer now (someone asking to join): at most one on screen at a time.

On Android the ticket is filled with `primaryContainer`, 20 dp radius, the perforation in the
content color at 50 %, and the whole stub clickable (at least 80 dp wide).

## The code as signage

Each character in its cell with the soft accent fill, no border. Large cell for the open room's
code: 40 × 52 px, 30 px text, 4 px between cells and 16 px between groups. Small cell inside an
invitation: half of everything (20 × 26 px, 15 px text, 2 and 8 px). On Android the code has no cell
background: each character in a slot 0.9 times the text size, half a slot between groups.

## Images in the chat

- **In a bubble**: under the text, 8 px corners, in its own proportions: 232 px wide, or 150 px when
  it is taller than wide, up to 300 px tall. Never enlarged: one thinner than 64 px is whole in the
  middle of a 64 px tile. Mid grey behind what is transparent, so dark and light drawings read in
  any theme. While it comes, a blurred preview of the same size, so the list does not jump.
- **On its way or lost**: the picture at 45 %. In the middle, a 48 px dark disc with the progress
  ring in accent: with a cross on one's own, to cancel it, and with an arrow instead of the ring
  when it waits for a click. A failure is said under the picture, with its actions as links,
  together on the next line when they do not fit.
- **In the tray**: 64 px tiles 8 px apart above the field, each with a 22 px dark cross in its
  corner; "GIF" in a small pill on animations.
- **Dropping a file**: the whole chat is the target: accent fill and a 2 px dashed accent outline,
  the icon and one sentence.
- **Viewer**: over the whole window, black at 94 % in any theme. A 64 px bar with who and when on
  the left, Save and close on the right; previous and next at the sides. At most twice the picture's
  size.
- **In a notice** of the closed chat: a 44 px thumbnail at the end.
- What floats over a picture (disc, crosses, tag) is dark with light content in any theme.

## Motion

| Token | Duration | Curve | For |
|---|---|---|---|
| Press | 60 ms | `ease-out-expo` | a button when pressed |
| Hover | 90 ms | linear | color and background |
| Quick | 140 ms | `ease-out-expo` | switches, badges |
| Panel | 200 ms | `ease-out-expo` | panels, menus, toasts, dialogs |
| Screen | 260 ms | `ease-out-expo` | screen change; the new one slides 36 px |
| Moment | 420 ms | `ease-out-expo` | opening a room, joining one, handing it over |

Everything that leaves lasts 70 % of its entry, with `ease-in-out`. Blocks of a screen and items of
a list are staggered by 30 ms; menu options by 15 ms. Switches, toasts and the selected destination
move with a critically damped spring. With reduced motion only short fades remain (no slides,
scales or staggers); KDE's animation speed factor multiplies durations, and 0 animates nothing.

## Do

- Request every color from the palette in `crates/ui/src/theme.rs`; it is the only place with fixed
  colors, and a test checks it.
- Draw each person as a seat, with radii of 42 % and 18 % of the side.
- Tell the connection state with its lamp and in words ("Direct", "Relay · 61 ms").
- Put room codes in signage cells, in groups of three.
- Use a ticket, with its perforation and stub, for what leads into a room: an invitation, joining
  with a code, your own room's code.
- Keep one primary button per view.
- Reserve the space of what appears and disappears, so nothing moves.
- Respect reduced motion and the system's animation factor.
- Follow each platform's conventions: GNOME and KDE on the desktop, Material 3 with dynamic color
  on Android.

## Don't

- Use a pure gray or a fixed color outside `theme.rs`.
- Use live red for a warning or an error, or error red to say something is being shared.
- Put a shadow on a card at rest.
- Draw round avatars.
- Show numbered free seats to a guest: they do not know the capacity.
- Write a room code inline or in monospace.
- Add a third font weight or another family.
- Make anything wait for an animation to accept a click.
- Highlight more than one ticket at a time.
- Build the dark neon "gamer" lobby or the gray toolkit window with a single accent color.

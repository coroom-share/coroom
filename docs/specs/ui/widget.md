# coroom-ui: widget, widget::typography, widget::buttons, widget::field, widget::slider, widget::select, widget::seat, widget::code, widget::ticket, widget::badge, widget::notice, widget::state, widget::sidebar

## widget
Components of the design system, built from `iced` widgets and the classes of `crate::style`:
typography, buttons, validated fields, switches, list rows with a seat, status badges, inline
banners, toasts, modal dialogs, labelled progress, selectors, sliders, shortcut keys, sidebar, rail,
page header, cards, settings groups and the empty / loading / error states. Coroom-specific: the
seat (`avatar`, `empty_seat`, `vacant_seat`; with photo, lamp and in a row in `crate::avatar`), the
room code as signage (`code_cells`) and the ticket (`ticket`). All public items are re-exported at
`coroom_ui::widget::*`; submodules are private.

## widget::typography
| Item | Spec |
|---|---|
| `Text<'a>` | `iced_widget::Text` with coroom's `Theme` and `Renderer`. |
| `title` | Page title, 26/600 (`text::TITLE`, SEMIBOLD). |
| `heading` | Section heading, 18/600. |
| `body` | Body, 14/400 (UI font). |
| `strong` | Body in semibold (row and card titles). |
| `secondary` | 13/400, secondary colour. |
| `caption` | 12, secondary colour. |
| `mono(content, size)` | Monospace (codes and fingerprints). |
| `px(value)` | Shortcut: text size as `Pixels`. |

## widget::buttons
- `Button<'a, M>`: themed, animated button (`crate::animate::AnimatedButton`).
- `Kind`: Primary (main action), Normal, Flat, Link (flat with the accent), Destructive,
  DestructiveFlat, DestructiveSoft (faint red background: dangerous actions that are not close or
  leave). Maps to a `ButtonClass` and to the icon's `SvgClass` (OnAccent, OnDestructive, Accent,
  Tone(Error), Text); `glyph(enabled)` gives that icon class, or `Disabled` when the button has no
  `on_press`, so the icon dims with its label.
- `button_with(kind, label, leading, on_press)`: text button with an optional leading icon
  (size::ICON, gap XS). Without `on_press` it is disabled. Padding 8×16, content height
  `CONTROL - 16`.
- `primary`, `normal`, `flat`, `destructive`: shortcuts for `button_with` without icon.
- `icon_button(glyph, description, on_press)`: icon-only square button (CONTROL side, flat, press
  scale) whose description is shown as a tooltip (also for accessibility).
- `with_tooltip(content, tip)`: content with a tooltip below (caption text, padding 4×8, Toast
  class, gap 4).

## widget::field
- `Field<'a, M>` / `field(label, value)`: labelled text field with validation. Builder methods:
  `placeholder`, `on_input` (without it the field is disabled), `on_submit` (Enter), `error`
  (validation error), `hint` (help below, only when there is no error), `secure` (password), `id`
  (for Tab focus), `monospace` (value in monospace, for codes).
- With `error` the border turns red (`InputClass::Invalid`) and the reason is shown below with a
  CircleAlert icon in the error tone; the error text must say the cause. The input shakes
  (`animate::Shake`) keyed by the hash of the error text, so each new error shakes once.

## widget::slider
- `switch(value, on_toggle)`: animated switch (22 px); without `on_toggle`, disabled.
- `Slider<'a, M>`: `iced_widget::Slider<u8>` with coroom's theme.
- `SLIDER_LABEL = 48.0` (private): width of the value label, so "200 %" fits without moving the rail.
- `slider(range, value, step, default, icon, label, class, on_change, on_release)`: small integer
  slider (percentages, levels) with its value on the right. `label` is the value already formatted
  for the reader ("150 %"); `icon`, if given, precedes it. `on_change` fires while dragging (also
  with arrow keys, `step` by `step`; shift step 1) and `on_release` on release, for saving. With
  Ctrl held, the handle returns to `default`. `class` adapts it to the background (window or panel
  over video); the rail takes the remaining width. Height `CONTROL - 12`.
- `slider_with(...)`: same with any leading element instead of a fixed icon (e.g. a button that
  mutes what the slider controls).

## widget::select
- `select(options, selected, on_select)`: dropdown that picks on release (`release_to_pick`),
  padding 8×12, body size.
- `menu(actions, label, on_action)`: row action menu: a "`label` ▾" button that drops down
  `actions` (their `Display` text) and calls `on_action` with the chosen one. It keeps no
  selection: it always shows `label`. Padding 6×10, secondary size.
- `select_fixed(options, selected, on_select, width)`: fixed-width dropdown for long text options
  (window titles): otherwise the dropdown takes the width of the longest option and squashes the
  rest of the row. Options should come already cut (`ellipsize`) to fit.
- `ellipsize(text, max)`: `text` with at most `max` characters; if longer, cut and ended in "…"
  (trailing spaces before the ellipsis trimmed).
- `segmented(options)`: segmented selector, `(text, message, selected)` per option. The selected
  one has the soft accent fill with an accent outline that slides to the new one
  (`animate::Segments`) and semibold text; the rest regular. Each segment is always as wide as its
  text in semibold (`reserve`), so choosing another one moves nothing.

## widget::seat
- `initials(name)`: initials of a name ("Ana García" → "AG", "bea" → "B"), first two words,
  uppercase; "?" when empty.
- `avatar(theme, name, side)`: seat of `name`: initials in semibold on a colour stable for that
  name (`palette.avatar`), with the seat silhouette (rounded back, almost flat base). It is
  coroom's avatar; with a photo, `crate::avatar::avatar_with`.
- `empty_seat(number, side)`: free seat: the outline without fill, with its number (from 1) in the
  secondary colour, on a card or the window. Over video, `empty_seat_on`.
- `empty_seat_on(number, side, on)`: `empty_seat` on surface `on`; over video (`Surface::Overlay`)
  outline and number are light.
- `vacant_seat(side, on)`: outline only, no number. It is "your place" before taking it (while
  joining someone else's room, where the number of seats and yours are unknown); on connect, the
  real seat of the same size replaces it.
- `seat_outline(label, side, on)` (crate-private): seat outline with `label` inside (the number of a
  free seat, "+3" for those that do not fit in the row, nothing for a vacant one).

## widget::code
- `CodeSize`: `Large` (default; the open room's code, `sign::LARGE`) or `Small` (inside an
  invitation, `sign::SMALL`); `cell()` returns the cell measures.
- `code_groups(code)`: characters of a room code in groups of three ("k7q2mz", "K7Q 2MZ" and
  "K7Q-2MZ" give "K7Q" and "2MZ"): uppercase, non-alphanumerics dropped. If not a multiple of three,
  the last group is short.
- `code_width(characters, size)`: width of `code_cells` for a code of `characters` characters:
  cells + inner gaps + group gaps.
- `code_cells(code, size)`: the room code as signage: each character in its fixed-width cell, in
  semibold, cap-centred, grouped by three with a larger gap between groups. Width does not depend
  on the letters.

## widget::ticket
- `perforation_dots(height)`: start of each dot of the dotted rule of a ticket of `height`: whole
  dots, evenly spaced (`ticket::PITCH`), centred in the height (floor), none if shorter than a dot.
- `Perforation` (private widget): the vertical dotted rule: a column of small round dots
  (`ticket::DOT`, outline colour) as tall as allowed. No events, no focus. The dots are all the
  rule draws, so they must be visible on their own.
- `ticket(body, stub)`: card with the body on the left (who invites, to which room; or the own
  room's code), a dotted vertical rule and the stub on the right with the action ("Entrar",
  "Copiar"). A tonal card like the rest; the dotted rule is the only distinction. Takes the given
  width; the stub takes what it measures. Uses `Length::Shrink` so the row (and ticket) measures
  its content instead of stretching with the rule.
- `ticket_with_height(body, stub, height)`: with `Length::Fill` it fills the given height (a ticket
  as tall as the block beside it in an `equal_height_row`) and the rule spans it; stub stays
  centred.
- `ticket_with_footer(body, stub, footer, height)`: `ticket_with_height` with a line under both
  body and stub, as wide as the card (the Join card's error and advisory lines, so each sentence
  stays on one row); the rule spans the body and stub only.
- `ticket_accent(body, stub)`: highlighted ticket with soft accent fill and accent border
  (`ContainerClass::CardAccent`), for one that asks for an answer now (someone asking to join the
  room). At most one on screen at a time; the rest use `ticket`.

## widget::badge
- `status_badge(tone, label)`: status badge: tone dot and text, in one line; if it does not fit,
  "…" and the full text on hover (`one_line`).
- `status_badge_with(tone, content)`: same with any content after the dot (e.g. text written with
  `badge_text`). For a changing figure, `status_badge_steady`.
- `status_badge_steady(tone, content, samples, keep_widest)`: badge whose width does not change
  with what it shows ("● 14 ms", "● host · 2 ms"): the pill measures the largest of `samples` (the
  same as `content` with the widest digits, each after its dot), dot and content centred with equal
  margins, no trailing gap. With `keep_widest`, samples cover the usual case not the worst: if
  `content` does not fit, the pill grows once and never narrows (`Reserve::keep_widest`).
- `icon_badge(tone, glyph, label)`: badge with a 12 px tone icon instead of the dot, same frame
  and centred text ("Solo voz").
- `cap_centered(content, size)`: content (text of `size` px in the UI font) with the centre of its
  capitals and digits at the centre of its box: the excess or deficit from font metrics
  (`font::cap_drop`) is added below or above (shift = 2·cap_drop·size; ignored below 0.05). For
  content centred in a pill; with Inter nothing changes.
- `badge_text(content)`: badge text, 12/600, absolute line height 16.
- `dot(tone)`: status dot (changes tone with a fade, `ToneFade`).
- Private: `badge_line` (dot and content on one line, gap 6, dot at cap-centre height),
  `badge_frame` (pill: padding 3×10, content centred both axes, `ContainerClass::Badge`, tone
  fade), `dot_shape` (dot without its own fade, for use inside something that already fades).

## widget::notice
- `tone_icon` (private): Info/Neutral → Info, Success → CircleCheck, Warning → Warning, Error →
  CircleAlert, Live → Radio.
- `banner(tone, message, action)`: inline notice (info, warning or error) with an optional flat
  action button.
- `toast(tone, message)`: short notice at the bottom; max width 560; neutral tone uses the overlay
  icon colour.
- `with_toasts(base, toasts)`: toasts over `base`, bottom right, newest at the bottom. Each comes
  with its own motion (`crate::animate`: enters from below, leaves to the right folding, the others
  slide into place). Always the same shape (two-layer stack), with or without toasts: if the root
  changed type, iced would drop the state of the whole UI (page scroll, focus) every time a toast
  appears or leaves.
- `dialog(title, content, actions)`: dialog: title, body and actions on the right; max width
  `size::NARROW`.
- `modal(base, dialog, on_dismiss, shown, slide)`: `base` with `dialog` above, over a scrim;
  clicking outside sends `on_dismiss` (Esc is handled by the app). `shown` (0 to 1, already eased)
  is its entry progress: the scrim darkens and the dialog rises into place from `slide` px lower
  (text is not scaled: that would change glyph rasterisation every frame). Same shape with or
  without dialog (see `with_toasts`): opening or closing the diagnostics must not send the page back
  to the top.

## widget::state
- `progress(label, value, phase)`: progress with its text (never an unexplained indicator). `value`
  in `[0, 1]`; `None` is indeterminate and animates with `phase` (`[0, 1)`, advanced by the app):
  grows and restarts (`min(fract(phase)·1.2, 1)`).
- `empty_state(glyph, title, explanation, action)`: empty state: icon, title, explanation and an
  action (max width 420).
- `error_state(title, cause, action)`: error state: what happened, why and what to do; the action
  is a Normal button with the Refresh icon (max width 460).
- `skeleton(label, rows)`: loading skeleton: `rows` grey rows with a caption saying what is loading.
- `shortcut(keys)`: keys of a shortcut ("Ctrl", ",") as keycaps.

## widget::sidebar
- `NavItem<M>`: sidebar entry: `icon`, `label`, `selected` (current page), `on_press`, `badge`
  (counter: pending requests…).
- `sidebar(header, items, footer)`: sidebar: header, entries and footer (user and server). The
  selected entry has a soft accent fill and the icon in the accent colour.
- `list_row(leading, title, subtitle, trailing)`: list row: something in front (avatar or icon),
  title, subtitle and actions at the end.
- `boxed_list(rows)`: list grouped in a card with separators (GNOME `boxed-list`).

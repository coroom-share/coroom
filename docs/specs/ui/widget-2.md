# coroom-ui: widget::rail, widget::rail::entry, widget::page, widget::settings, widget::slots, widget::ring, widget::drop

## widget::rail
| Item | Spec |
|---|---|
| `RAIL_ITEM = CONTROL + XS` | Side of a rail destination (its clickable area, a bit taller than a control). |
| `RAIL_GLYPH = 28.0` | Side of a destination's icon box (20 px icon and its corner mark). |
| `RAIL_NARROW = RAIL_ITEM + 2·XS` | Collapsed rail width: icons only. |
| `RAIL_WIDE = SIDEBAR - XL` | Expanded rail width: icons and names. |
| `RAIL_WIDE_FROM = RAIL_WIDE + CONTENT + SIDEBAR` | Window width from which the rail expands: expanded rail, content and a side column (room chat, Settings sections), about 1300 logical px; a maximised window on a 1366 px or wider screen has it. Below, the page keeps the room and the rail shows icons, like GNOME's adaptive sidebar. |

- `rail_is_wide(width)`: whether a window of logical `width` gets the expanded rail.
- `RailItem<'a, M>`: `glyph` (20 px icon or avatar; the selected one in the accent), `label`
  (name, expanded), `tip` (tooltip of the collapsed rail: name and its shortcut), `mark` (mark over
  the icon corner, e.g. the "live" dot), `count` (quantity, e.g. guests: at the end when expanded,
  bottom right when collapsed), `on_press`.
- `rail_count(count)`: small rail counter (one or two digits centred in a slot as wide as "88").
- `rail_glyph_id(index)`: id `rail-glyph-{index}` of the icon box of destination `index` (`top` then
  `bottom`): tests measure that it does not move.
- `rail_tooltip(content, tip)`: tooltip of a rail destination or button: to the right, over the page.
- `rail(header, top, footer, bottom, selected, wide)`: navigation rail on the left (GNOME adaptive
  sidebar): `header` (the brand) on top, `top` destinations, a gap, `footer` (the open room) and
  `bottom` destinations at the bottom. `selected` is the index among all (`top` then `bottom`): its
  background slides with a spring to the new one (`animate::Segments`, with stops skipping the gap
  and footer). Collapsed (`wide` false) shows only icons, names on hover. Width fixed per mode and
  the footer keeps its slot even when absent, so nothing changing in the rail moves the page.

## widget::rail::entry
- `rail_entry(item, index, selected, wide)` (private): one destination. Always the same layers
  (icon and mark; content and figure): the mark or count appearing does not change the tree or move
  the icon. When expanded, the count sits in a slot as wide as the widest badge even when absent:
  its appearance (a guest arrives) does not narrow the name.

## widget::page
- `page_header(title, subtitle, actions)`: page header: title (26, semibold), subtitle in secondary
  and actions on the right. No overline: the title is enough.
- `page(key, content)`: scrolling page with content centred up to the max width (`size::CONTENT`).
  `key` (hashed) says which page it is (each remembers its position) and content above does not
  push what is being viewed (`crate::scroll::Anchored`).
- `card(content)`: card: fill and thin outline, no shadow.
- `card_button(content, on_press)`: whole clickable card.
- `equal_height_row(cards, spacing)`: row of cards of equal height (the tallest). An iced row does
  not equalise heights (a `Length::Fill` card in a shrinking row ends at zero), so it is a stack:
  below, `cards(false)` inside `Measure`, which only provides the height (with `Length::Shrink`;
  neither drawn nor receiving events or focus); above, `cards(true)`, the real ones with
  `Length::Fill`.
- `Measure` (private widget): takes the space its content would take without drawing it, without
  events and without operations (focus, `id`).

## widget::settings
- `section(title, description, rows)`: settings group with title (GNOME `preferences-group`).
- `section_with(title, description, trailing, rows)`: `section` with something at the end of the
  header, aligned with the title (a status icon with detail on hover, a "Restablecer" button). It
  is always there (or its slot): the header does not change height when it appears.
- `setting_row(title, below, when, control)`: uniform settings row, the same in all sections:
  title and what goes below (description, a notice) on the left, the fixed-width "when it applies"
  column (a `crate::tag::column`; `None`, no column) and the control on the right. So the row does
  not change height when a value changes, whatever changes with it (a widening control, a longer
  description) goes in a slot sized to its largest variant (`reserve`).
- `pref_row(title, subtitle, control)`: `setting_row` without the "when it applies" column.
- `pref_row_with(title, below, control)`: `pref_row` with any element under the title.
- `copy_field(value, on_copy)`: monospace value with a copy button (tooltip "Copiar").

## widget::slots
- `slot(content)`: child that may be absent: `content` or, without it, a gap that keeps its
  position among the children (a shrinking `Space`, not a 0×0 one, which rows, columns and stacks
  drop). What follows keeps its index and its state (scroll, focus, drag). It reserves no size: for
  that, `reserved` or `reserve`. In a row or column with `spacing`, the gap also takes the spacing;
  where that matters, let the shown content provide the space (a `padding`).
- `reserved(width, height, content)`: fixed-size slot with `content` centred or empty: showing or
  hiding an icon or button of known size does not move the surroundings.
- `reserve(samples, content)`: slot as large as the largest of `samples` (each variant of a badge,
  for example), with `content` or empty, measured by the renderer at layout with the real font
  (`slot::Reserve`). Left aligned; `.align_x` for something else.
- `steady(samples, content)`: stable-width slot for a pill's content: `content` centred in the
  width of the largest sample (the same with the widest digits, measured with the real font), so the
  pill does not change width with each value and the slack is split on both sides.
  `Reserve::keep_widest` for samples of the usual case.
- `figure(style, value, widest)`: fixed-width number: `value` written with `style`, right aligned in
  a slot as wide as the widest of `widest` written the same way ("888 ms", "88,8 Mbit/s"). Width is
  not computed from assumed font metrics: the renderer lays out each sample and the slot takes the
  largest (`reserve`). iced cannot request tabular figures, so each sample is laid out with every
  digit from 0 to 9 (`digit_variants`): with proportional digits the widest is not always 8 (in
  Inter it is 4). If `value` does not fit, the slot grows to it.
- `digit_variants(sample)`: `sample` with all its digits replaced by each of 0–9 (ten strings), or
  the sample alone if it has no digit.
- `figure_centered`: `figure` centred in its slot: for a lone figure inside a pill (a counter).
- `figure_after`: `figure` left aligned: for a figure following text on the same line outside a
  pill ("servidor · 12 ms"), where the slot's slack goes at the end not in the middle. Inside a
  pill, `steady` with the whole line.
- `count(style, value, format, widest)`: `figure` of a number that counts up to its new value
  (`animate::Count`); `format` writes it ("48 ms"). `count_after`: left aligned, like
  `figure_after`.
- `one_line(full, style)`: single-line text written with `style`: if it does not fit, it is
  shortened with "…" (measured with the renderer) and shows `full` on hover (`slot::OneLine`). For
  pills, labels and data lines that must not wrap or change height.
- `gap(pixels)`: fixed square space. `fill()`: space that pushes what follows to the end of a row.

## widget::ring
- `ring(value)`: progress ring of `RING` (40) px, from 0 to 1, clockwise from the top: the track in
  the overlay text at 20 % and the arc in the accent, 3 px with round ends. iced has no arcs, so
  each of its 101 steps is an SVG (`ring_arc(step)`) made once and tinted by the theme; a change
  smaller than a step (`ring_step(value)`) draws nothing new. It keeps its shape at 0, without arc.

## widget::drop
- `drop_target(label)`: what covers a place where a dragged file can be dropped: image icon and
  label in the middle of a `ContainerClass::DropTarget`, with a dashed outline in the focus colour.
- `Dashes` (private widget): the outline; it draws `dashed_outline(width, height)` (an SVG rounded
  rectangle, 2 px inside its box) and makes it again only when its size changes.

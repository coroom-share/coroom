# coroom-ui: scroll, scroll::anchor, scroll::widget, slot, slot::reserve, slot::reserve::widget, slot::one_line, slot::one_line::widget

## scroll
The scrolling container of pages: nothing above pushes what is being viewed, and each page
remembers its position.

iced matches widget state by tree position, so all pages (Home, Share, each Settings section) share
the same `scrollable` and its position: a new page opened at the height the previous one was left.
`Anchored` wraps that `scrollable` and, on every layout:

- **One position per page**: with a different `key`, it stores the position of the page being left
  and restores the new page's one (top if first time), clamped to the maximum.
- **Scroll anchoring** (like CSS `overflow-anchor`): remembers the first page block visible at the
  top and where it was; if on the next layout something above changed height and the block moved
  (≥ 0.5 px), it scrolls by the same amount so it stays put (clamped to `[0, max]`; only when the
  offset is > 0). Blocks are the children of the first node with more than one child, descending
  from the content (the page column); they are identified by position, which does not change
  because page layers and slots are always present.

The `scrollable` state is private; it is read and moved with iced operations
(`operation::Scrollable`), as a task would.

- `Anchored<'a, M>::new(key, content)`: `content` is a vertical `scrollable`; `key`, the page it
  shows. Converts into `Element`.

## scroll::anchor
- `State`: page of the last layout (`key`) and its `offset`; saved `offsets` per page left; current
  `anchor`.
- `Anchor`: the block seen at the top: its child path from the content and its y in it.
- `Scroll`: what is known of the `scrollable` after a layout: bounds, content bounds, offset.
- `Probe`: operation reading the state of the top `scrollable` (without descending into its
  children).
- `Move`: operation moving the top `scrollable`: `By(dy)` relative or `To(y)` absolute.
- `blocks` (private): page blocks: children of the first node with more than one, descending.
- `pick_anchor(content, offset)`: first block visible with the content scrolled by `offset`.
- `find(content, path)`: current y of the block at `path`, if it still exists.

## scroll::widget
- `impl Widget for Anchored`: delegates everything to the inner `scrollable`; `layout` applies the
  per-page position and anchoring described above.

## slot
Slots: whatever may appear always has its place, and whatever changes width does not move its
surroundings (nothing pushes the scroll or what is being viewed).

iced matches each widget's state (scroll, focus, typed text, slider drag) with its position among
children, not with a name: if something appears before a list, the list changes position, iced
takes it for another and resets it to the top. And rows, columns and stacks drop fixed-size-zero
children at construction (`Space` 0×0, `widget::gap(0.0)`), so those do not keep the place.

- `Reserve`: always takes the size of its largest sample, measured by the renderer at layout with
  the same font (no assumed metrics), whether it shows something or nothing. Fixed-width numbers
  (`widget::figure`) are built on it: iced cannot ask the font for tabular figures.
- `OneLine`: single-line text that, if it does not fit, is shortened with "…" (measured with the
  renderer, not by characters) and shows the full text on hover.

The user-facing functions live in `crate::widget` (`slot`, `reserve`, `reserved`, `figure`,
`one_line`).

## slot::reserve
- `Reserve<'a, M>`: slot always as large as its largest sample (width and height separately), with
  the shown content (or nothing) aligned inside. Children are `[shown, samples…]`. Samples are laid
  out but not drawn and receive no events or operations (focus, `id`); the shown content is the
  first child, so its state does not move whether it appears or not. If the shown content does not
  fit (it should), the slot grows to it rather than overlap its neighbour. Shown content is laid out
  with `Length::Shrink` on loose limits.
  - `new(samples, content)`: content (or empty) left aligned and vertically centred.
  - `keep_widest()`: if the shown content made it grow (a figure with more digits than the
    samples), it does not narrow again while it stays in the UI: grows once and does not jump width
    at each value crossing the limit. For samples covering the usual case, not the worst. Stored in
    the tree state (`Widest`).
  - `keep_widest_in(widest, key)`: like `keep_widest` but stored in `widest` under `key` instead of
    the tree: shared by every slot with the same `widest`, survives the slot leaving and returning,
    and restarts from zero when `key` changes (another kind of text), so a passing longer text does
    not leave it wide forever.
  - `align_x`, `align_y`: alignment of the shown content (numbers: right).
- `SharedWidest`: widest and tallest size taken by the shown content of one or more `Reserve`s with
  `keep_widest_in`, outside iced's tree (`Arc<Mutex<(String, Size)>>`, poisoning ignored): shared by
  copies of a piece drawn in two places (the room pill in the bar and over the video) and survives
  one disappearing and coming back. Keyed by the kind of what is shown (e.g. the text with digits
  replaced by `#`); a different key measures again from zero.
  - `get(key)`: stored size for `key` (zero if the key differs).
  - `widen(key, size)` (module-private): max of `size` and the stored size for `key`, stored; with
    another key, starts again from `size`.

## slot::reserve::widget
- `impl Widget for Reserve`: lays out all children on loose limits, takes the max size (with the
  `keep_widest` / shared widest applied), aligns the shown node; draw, operate, update,
  mouse_interaction and overlay go only to the shown child.

## slot::one_line
- `OneLine<'a, M>`: single-line text: if it does not fit the given width, it is shortened with "…"
  and the full text appears on hover. The cut is measured with the renderer (the real width of
  each attempt, with the text's font) and remembered while text and width do not change. `inner`
  (what is drawn: the full text, or the cut one with its tooltip) is decided at layout, when the
  width is known.
  - `Style`: how the text is written (size, font, class): used both for display and measuring, so
    both use the same font.
  - `new(full, style)`, `width(width)` (`Shrink`: the text's width, up to what is allowed; `Fill`:
    everything allowed).
  - Operations reach the text it draws (the cut one when it is cut), so a test can read it.
  - `measure` (private): width of a string on one line, unbounded.
  - `cut(max, …)` (private): binary search for the longest prefix that fits in `max` (+0.5 px
    tolerance) ending in "…" (or "…" alone); `None` if the full text fits or `max` is infinite.
- `Cut` (state): text and width (bits) it was measured for, and the cut text or `None` if it fits.

## slot::one_line::widget
- `impl Widget for OneLine`: the shown child is decided and diffed at layout (the `diff` hook does
  nothing); the cut is recomputed only when the `(text, width)` key changes.

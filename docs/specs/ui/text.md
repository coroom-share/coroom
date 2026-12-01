# coroom-ui: selectable, release, editor

## selectable

Text that can be selected with the mouse and copied, with clickable links: the chat message text. `iced` 0.14 does
not provide it (its `rich_text` is read-only), so this widget lays out one paragraph per line of the text and does
the selection itself:

- dragging with the left button selects; double click selects the word; triple click the line; Shift+click extends
  the selection;
- Ctrl+C (command modifier + key that maps to Latin `c`) or the right button copy the selection (right button
  without a selection propagates to the parent, so the parent can copy the whole message);
- a click without dragging on a link opens it; a click elsewhere clears the selection (and is not captured);
- a selection only starts over the text itself (or when extending an existing one with Shift): a click in the empty
  space right of a short line counts as a click elsewhere;
- the selection is drawn with the text-field selection colour (`accent_bg` at alpha 0.35) unless
  `Selectable::selection` sets one.

Public API:
- `Selectable<'a, Message>`: the widget; built with `selectable`. `From<Selectable> for Element`.
- `selectable(content)`: selectable text with no links; defaults: wrapping `WordOrGlyph`, width `Fill`,
  class `TextClass::Inherit`, renderer default size and font.
- `links(iter of (byte range, url))`: parts of the content that are links. Ranges that are empty, out of bounds or
  not on char boundaries are dropped; sorted by start; must not overlap.
- `size`, `font` (default: renderer's), `wrapping` (default: by words, then by glyphs if a word does not fit),
  `width` (default: all available), `class` (text colour), `link_color` (default: the text colour),
  `selection` (selection background colour), `on_link(Fn(url) -> Message)` (message when a link is clicked),
  `on_copy(Fn(text) -> Message)` (message to copy the selection: Ctrl+C or right button).

Internals (`selectable::{state, text, draw, events, widget}`):
- `Shape` (width, size, font, line height, wrapping, link colour): what decides paragraph layout; if only the
  width changed, paragraphs are resized; any other change reshapes them all.
- `Piece`: a run of a line with the same look (plain or link, selected or not); byte range in the whole content and
  link index in `links`.
- `Line`: one line of the content (up to a newline) with its laid-out paragraph and the selected part (relative to
  the whole content) it was shaped with; only lines whose selected part changed are reshaped (`reselect`).
- `State`: `anchor`/`head` byte offsets (equal: nothing selected), link under the pointer at press time (opened on
  release only if released over the same link without dragging), hovered link, last click, modifiers. When the
  content or links change (another message in the same place), the selection, drag and link state are reset.
- `offset_at(point)`: nearest byte offset to a widget-relative point; above the widget → start, below → end.
- `over_text(point)`: whether a point is over the glyphs of some line (half-pixel slack so a glyph edge counts),
  not over free space to the right or between lines.
- `line_ranges`: line ranges without the breaks (`\n`, and the `\r` of `\r\n`). An empty line is shaped as `" "`
  so it keeps its height.
- `word_at`: the word (letters, digits, `_`) around an offset; between two signs or spaces, the next character;
  mid multi-byte character, the character's start.
- `line_at`: the line (without break) containing an offset.
- Link underline: 1 px, like `rich_text`'s, slightly above the baseline:
  `size + (line_height - size) / 2 - size * 0.08`.
- Mouse cursor: text while dragging; pointer over a link when `on_link` is set; text over glyphs; else none.

## release

Drop-downs that pick on **release**, like GTK and Qt menus: iced 0.14's `pick_list` picks as soon as an option is
pressed, so a regretted click (press, move away, release outside) has already acted. `release_to_pick` wraps the
drop-down and only passes the press to the menu when the button is released over an option. The scrollbar of a long
menu receives the press immediately so it can be dragged.

On opening, the menu comes out of the button: it grows from 96 % to 100 % (`MENU_START_SCALE = 0.96`, origin at the
top centre, the button edge) and is revealed top to bottom, so its options appear staggered (`Token::Panel` duration
and easing; no motion with reduced animations). It can be used from the first frame: the animation only changes how
it looks. The reveal clip keeps a 16 px margin on the sides and bottom because the menu shadow sticks out.

Every menu carries the beak (`crate::beak`): the panel moves `tokens::beak::HEIGHT` away from the button (down when
it opens below, up when above, landing on whole pixels) and the beak fills the gap, its tip under the button's
centre. The overlay's layout is a frame holding the panel and the beak (iced clips an overlay to its layout), with
the panel as its only child; every call to iced's menu gets that child.

- `ReleaseToPick<'a, Message>` / `release_to_pick(content)`: makes the menu opened by `content` (a `pick_list`) pick
  on left-button release over an option, not on press. Pressing over an option and releasing outside picks
  nothing. `From<ReleaseToPick> for Element`.
- State: `armed` (left button pressed over a menu option, not yet released), `open` (menu was open the last time it
  was requested, to know when another opens), `opened_at`, `now` (last frame timestamp), `motion` (motion of the
  last draw, `Theme::motion`). `opening()` = how far the menu opened, eased (1 = fully).
- Opening the drop-down on press: the next frame starts unfolding the menu (from then on the menu requests further
  frames). A new menu discards a press from the previous one (closed with the button still down). Plays
  `sound::Cue::Open` on open and `Cue::Close` on close.
- Whether the cursor is over an option is told by iced's own menu: its list asks for the pointer cursor over
  options, and its `Scrollable` hides the cursor over the scrollbar (the same zone where it grabs the bar on press).
- Menu events: press over an option is held (menu stays open, the page below does not get it); press elsewhere in
  the menu (scrollbar, border) goes to the menu at once; release over an option replays the press to the menu (which
  picks); the release is always forwarded too (the scrollbar ends its drag with it).

## editor

Style of the multi-line text field (iced `text_editor`): the room chat, in the window (like single-line fields) or
floating over the video (translucent dark).

- `impl iced_core::theme::Base for Theme`: what iced asks of a theme for multi-line fields (mode and base colours).
  Default: dark preference → `Mode::Dark`, else light; `Accent::Blue`, default fonts. Name `"coroom"`, no iced
  palette.
- `EditorClass`: `Normal` (default; on the window or a card) and `Overlay` (over the video, inside an `Overlay`
  panel).
- Normal: card background (button colour when disabled); border like single-line fields: visible on its own at
  rest (outline, 1 px), secondary text on hover (1 px), focus colour when focused (2 px); radius
  `radius::CONTROL`. Disabled, the placeholder is not painted (it would read as typed text); disabled value uses
  disabled text colour. Selection `accent_bg` at 0.35.
- Overlay: overlay text at alpha 0.08 (0.04 disabled) as background; border focus 2 px / overlay text 0.7 on hover /
  `style::OVERLAY_TRACK` at rest; placeholder overlay secondary (transparent when disabled); selection `accent_bg`
  at 0.45.

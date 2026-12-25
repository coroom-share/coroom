# coroom desktop: room chat (`ui::screens::chat`)

## overview

The room chat, for host and guest: messages, system notices, the editor, bubbles, the unread
counter, the desktop notification and the sound. Items carry no doc comments: documentation lives
in this spec.

- Messages come from the session (`SessionEvent::ChatMessage`, end-to-end encrypted with the MLS
  epoch key) in the order the host sets; one's own text is not drawn when sent, but when it comes
  back with `own` (an image is, at once: [`chat-images.md`](chat-images.md)). On entering, the
  history arrives (`SessionEvent::ChatHistory`, the last 50) and replaces what was there.
- System messages (joins, leaves, permissions, kicks, clearing) are **local**: this computer makes
  them from what it already knows; they do not travel and cannot be forged.
- With the panel closed each new message raises the counter and shows in a **bubble** for 5 s (up to
  three stacked and "and N more"); with the window unfocused, also a desktop notification. The sound
  plays with the panel closed or the window unfocused, never for system messages.
- A message may carry an image: the tray, the pictures, the viewer and animations are in
  [`chat-images.md`](chat-images.md).
- While the editor has focus (`State::composing`) keys go to the chat and not to the game (`runner.rs`
  diverts them); `Esc` gives the keyboard back to the game without closing the panel.

## model

- `INPUT_ID`: id of the editor (to focus it and know whether it has focus). `BUBBLE_LIFE` (5 s).
  `BUBBLES_SHOWN` (3; the rest, "and N more"). `ENTRIES_MAX` (500): messages and notices kept (the
  oldest go). `ENTRIES_SHOWN` (150): drawn at first (the latest); the earlier ones behind "See the N
  earlier". `COUNTER_FROM`: characters from which the editor counter shows. `SOUND_GAP` (1 s):
  minimum time between two message sounds (a burst sounds once). `CLOCK_REFRESH` (1 h): how often the
  time zone is reread (daylight saving changes).
- `Piece { range, link }`: a piece of a message text: its byte range and the URL when it is a link.
  `pieces(text)`: the pieces of `text` (`segments`) as ranges, computed once when the message arrives.
- `Entry`: a chat message or a system notice with its local time already computed. Each entry has
  its own stable key (`seq`, set by `State::push`) with which the list keeps what `iced` measured of
  each row even when the oldest go. `Entry::Message { seq, line, pieces, clock }`: someone's message
  with its pieces and `HH:MM`. `Entry::System { seq, spans, at_unix_ms, clock }`: a local notice (grey
  and centred), text pieces and whether they are bold, with its Unix time in ms (to sort it with the
  history).
- `Bubble { line, at }`: a just-arrived message and when it arrived.

## state

- `State`: the chat panel in view (guest: the "Chat" tab of the panel; host: also the room on screen,
  see `visible`); keys present (writing is possible); messages and notices oldest first; the next
  entry key; all entries drawn, not only the last `ENTRIES_SHOWN`; the draft; whether the editor has
  focus; unread messages; live bubbles oldest first; why the last message did not go (the
  `ChatError` sentence from `remote::chat_text`, `chat-error-*` in `chat.ftl`: "You're going too
  fast: wait 3 s…"; a failed send points to the log, which has the raw error); what was last sent and has not come back (it returns to the editor on failure); asking
  to confirm clearing (host); whether the window has desktop focus; the room name for notifications
  ("Bea's room"); the host name (guest); who was in the room (guest), to say joins and leaves;
  whether "You joined the room" was said; this computer's permissions (guest), to say changes; the
  own room's guests with name and permissions (host); the last sound; the UTC offset and when it
  was read.
- `Msg::{Toggle, Open, Close, Escape, Edit, Send, Composing, WindowFocused, AskClear, ConfirmClear,
  CancelClear, ShowOlder, Picture}`: `Ctrl+Alt+C` opens the panel on "Chat" with the cursor in the editor, or
  closes it when already writing; open (bar button, bubble); close; `Esc` with the editor focused (the
  keyboard goes back to the game, the panel stays); an edit; send (`Enter`); the editor gained or lost
  focus (the window checks after each event); the window gained or lost desktop focus; host: "Clear
  the chat" (asks to confirm), confirm clearing for everyone, do not clear; draw also the messages
  before the last `ENTRIES_SHOWN`; something about an image (`PictureMsg`).
- `takes_escape()`: whether `Esc` belongs to the chat (the editor has focus). `next_tick(now)`: when
  the next `Tick` is needed (the oldest bubble expires). `tick(now)`: bubbles expire. `reset()`: a
  new or closed room starts from zero (except window focus, time zone and the tickets of the
  images). `clock(now, at_unix_ms)`: the local `HH:MM`, reading the zone at most once per hour.
  `set_utc_offset(offset, now)`: fixes the offset (scenes and tests: a fixed time without asking the
  system). `system(now, spans)`: adds a system notice at the current time. `message(now, line)`:
  adds a message. `take_seq()`: a new entry key. `file_name(now, at_unix_ms, place, format)`: the
  name to save an image under. `give_back(text)`: what did not go returns to an empty editor, with
  the cursor after it.

## update

- `unix_ms_now()`: Unix time now in ms.
- `emphasize(text, bold)`: `text` in pieces, with the first occurrence of each of `bold` in bold (the
  values of the message variables: the name, the permission).
- `active(app)`: there is a chat going (own room open or inside one). `visible(app)`: messages are in
  view: the guest with the panel on "Chat" and the room in front (not from another rail page); the
  host with the room on screen (the chat panel sits fixed on its right), and only then: away from it
  a new message sounds and counts.
- `open(app)`: opens the panel on "Chat" and puts the cursor in the editor (if writing is possible);
  as a guest from another page it first goes back to the room, and the mouse comes back to write and
  click (the window confirms the change). `close(app)`: closes the panel (the keyboard goes back to the
  game). `blur(app)`: the editor loses focus. `tab_changed(app, tab)`: the guest changed tab in the
  panel (or closed it): the chat shows only in its own.
- `update(app, msg)`: a click or a key in the editor gives it focus (scrolling over it does not).
- `send(app)`: sends the draft; the editor empties, the list goes to its end (`Effect::ChatToEnd`,
  `to_the_end`) and the message is drawn there when it comes back from the host. With images in the
  tray they leave with it (`send_pictures`), and it waits for an image or a paste that is still
  coming.

## events

- `on_event(app, event)`: looks at the session events (messages, history, clearing, who joins and
  leaves, permissions) before the screen. What did not go returns to the editor unless something else
  was typed.
- `permission_changes(before, after)`: what changed for the notices, as `(given, what)`.
- `guest_permissions(app, allowed)`: guest: the host gave or took something (notices in the chat,
  besides the toast).
- `session_event(app, event, host)`: the history replaces the messages; local notices stay, in their
  place by time.
- `arrived(app, line)`: a message from someone else: counter, bubble, notification and sound depending
  on what is in view. Tone, volume and whether it sounds are in "Notifications" (`ui::notify`).
- `author_name(line, you)`: the author's display name: "You" for one's own (with `you`), their name,
  or "Host". `summary(line, max)`: the text for a notice, or "Image" when it only has an image.

## links

- `COMMON_TLDS`: top-level domains with which `domain.tld` (no path) already counts as a link.
- `link_target(word)`: where `word` leads if it is a link: `https://…` and `http://…` as is, and
  domains with a path, with three parts or with a known top-level domain (`coroom.example.com/guia`)
  with `https://` in front.
- `segments(text)`: the text in pieces, `(piece, where it leads if it is a link)`. The link shows as
  is (not shortened); surrounding punctuation (`.`, `,`, `)`, `»`…) is not part of it.

## view

- `Surface::{Window, Overlay}`: where the panel is drawn: in the window (host and waiting room, with
  the window theme) or floating over the video (guest, dark). `Look`: the colours of a surface (links
  and one's own name; over the always-dark video, the dark-mode accent). Its bubble fill is tonal,
  soft-cornered and without shadow: in the window one's own takes the soft accent fill and the others
  the background tone (sunk in the chat card); over the video both take the light veil of the bar
  groups and one's own is told apart by going on the right.
- `key_binding(press)`: editor keys: `Enter` sends, `Shift+Enter` breaks the line, `Ctrl+V` looks for
  an image before the text; the rest as usual.
- `panel(app, surface)`: the chat panel (messages and editor) for `surface`. Over the video it is the
  content of the room panel's "Chat" tab, always with the dark palette (`Night`); in the window it carries its header ("Room chat" and, in the
  own room, "Clear the chat"). `view(app)`: the panel with the window theme. `header`.
- `messages` (`view/messages.rs`): empty, what this chat is and who can read it (or why writing is not
  possible yet). Rows have stable keys so what `iced` measured of each survives the oldest leaving; at
  first only the last ones, the rest on request. `keyed_item`: wraps a keyed list row in a one-child
  column. `iced` 0.14's `keyed::Column` compares the tree it keeps with `Widget::diff` directly,
  without looking at the type (`Tree::diff` does); on clearing the chat it kept a message's tree
  (`row`, stateless) for the "You cleared the chat" line (`rich_text`, which needs state) and
  panicked ("Downcast on stateless state"). The column compares its children with `Tree::diff` and
  rebuilds the tree when the type changes.
- `message_row`, `outgoing_row`, `message_text`, `system_row` (`view/message.rs`): a message is the writer's seat
  (`AUTHOR_SEAT`, 28) and beside it the bubble with the name, the role ("Host"), the time and the text.
  One's own goes on the right, without a seat (one knows who one is) and with "You" in the accent. The
  bubble measures its text, up to the list width. Copy with the button that appears on hover (on the
  free side of the row) or with the right button. The text is selectable with the mouse (drag; double
  click for the word, triple for the line) and copied with `Ctrl+C` or the right button; links (the
  precomputed `pieces`) are underlined and open with a click without dragging. The selection colour
  is that of text fields (more opaque over the video).
- `composer` (`view/composer.rs`): the editor. `EDITOR_PADDING_Y` (8): its vertical padding.
  `min_height` bounds the text without the padding: with one line the box is as tall as the send
  button (`CONTROL`) and grows from there.
- `with_unread`, `bubbles` (`view/badges.rs`): the unread counter over a button of `side` px; without
  messages the counter layer stays empty, so the button stays in the same stack and keeps its state
  when the first arrives. As in the sketch: 16 px tall, round with one digit, in the corner of the
  button, without moving it. The bubbles of just-arrived messages (bottom right, panel closed): the
  three newest and "and N more", one line that fits in the bubble (a wide letter wraps instead of
  overflowing); a click opens the chat.

## files

All under `apps/desktop/src/ui/screens/chat/`. `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `model.rs` | Constants, `Piece`, `pieces`, `Entry`, `Bubble` |
| `state.rs` | `State` and its methods, `Msg` |
| `update.rs` | `emphasize`, `active`, `visible`, open/close/blur, `tab_changed`, `update`, `send` |
| `events.rs` | `on_event`, permission changes |
| `session.rs` | `session_event`, `arrived`, `author_name` |
| `links.rs` | `COMMON_TLDS`, `link_target`, `segments` |
| `pictures.rs`, `pictures/*.rs` | Images: tray, sending, receiving, animations, viewer ([`chat-images.md`](chat-images.md)) |
| `view.rs`, `view/*.rs` | `Surface`, `Look`, `panel`, `view`, header; messages, message rows, composer, counter and bubbles |
| `shots.rs`, `shots/*.rs` | Sample lines and pictures, and the scenes of the `chat` unit |
| `tests.rs`, `tests/*.rs` | Unit tests of private items |

## tests

- Unit (private items): `chat/tests/messages.rs` (history replaces and messages append; unread and
  bubbles with the panel closed; notifications only without window focus; sending waits for the echo
  and shows errors) and `tests/focus.rs` (`Esc` gives the keyboard back without closing; opening in
  immersive mode releases the mouse; clearing and system lines).
- Integration (public API): `apps/desktop/tests/chat_links.rs` (links are detected; emphasis marks
  the values). The end-to-end chat test stays in `apps/desktop/tests/chat/main.rs`.

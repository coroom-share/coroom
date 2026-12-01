# coroom desktop: home screen (`ui::screens::home`)

## overview

Home, the first page of the rail. Items carry no doc comments: documentation lives in this spec.

At the top, two unequal blocks: "Share my screen", the main one, with its button and the seat row
of **your room** (yours lit and the free ones numbered while the room is closed; who is really there,
with their lamp, when the room is open on this computer) and its state in words; and "Join with a
code". Below, the **tray** with what arrives from someone and expires (room invitations, as tickets
with their code and an `INVITATION_TTL` countdown; friend requests, as rows), and **Online**,
the connected friends in a seat row. Notices are not part of the tray: the one that prevents using
the server goes at the very top, the new-version and relay ones at the end. Each tray entry drops
from above when it arrives and folds with its height when it expires or is dismissed: what is below
slides instead of jumping. The full friends list has its own page (`friends`); home keeps the logic
of inviting and of **asking to join** a friend's room (`Msg::AskToJoin`): the button stays on
"Asked…" until the friend invites (joining on its own), says no, or `JOIN_REQUEST_TTL` passes.

## state

- `INVITATION_TTL` (60 s): how long an invitation lasts on home; then it disappears on its own.
- `INVITATIONS_SHOWN` (3): invitations visible at once (the newest). `ONLINE_SHOWN` (12): connected
  friends in "Online" (the rest in Friends). `ROOM_SEATS` (5): people seats that fit in the
  "your room" row (more are counted). `ROOM_SEAT`: their size, the room row's with the name below.
- `CODE_INPUT_ID` (`room-code`): the code field's id. Its placeholder says what goes there ("e.g.
  R4W 8TX", "p. ej. R4W 8TX") at body size and fits the narrowest field (`CODE_INPUT_NARROWEST`,
  160 px at the two-card breakpoint, minus `CODE_INPUT_PADDING` each side; `tests/code_placeholder.rs`
  measures it with the UI font), so it does not read as a code already typed; a typed code shows in
  semibold in groups of three as read elsewhere in the app (spaces are ignored when typing,
  `clean_code`), and each keystroke puts the cursor back at the end (`Effect::CursorToEnd`), past
  the gap between groups.
- `CODE_INPUT_MAX` (280): maximum width of the code field (in a narrow window the ticket takes the
  whole width and the field need not). `HERO_ROW_FROM` (840): content width from which the two top
  blocks go side by side; below that the code ticket would not fit in its 2/5. `BLOCK_PADDING`:
  inner margin of both blocks, sides and a bit less top and bottom (the first view fits without
  scrolling in the startup window). `JOIN_HEADER`: height of the ticket title and explanation, one
  line each. `CODE_INPUT_HEIGHT` (36, a control), `CODE_INPUT_TEXT` (22): code field height and the
  typed code's text size.
  `SECTION_GAP`: air above each page section (more than under its title).
- `Leaving { invitation, received, since }`: an invitation leaving the tray (expired or dismissed)
  and folding with its height: when it arrived (for the frozen countdown) and when it began to go.
- `State`: the code being typed and its error; when each friend's invitation arrived (one per
  friend); when the friends list or the last presence change arrived; which friends were asked to
  join and when (unanswered); invitations folding away; when each received friend request appeared
  (it drops from above).
- `Msg::{Code, Join, Accept, Ignore, Share, Invite, AskToJoin, AddFriend}`: type the code; join with
  it; join with an invitation (by its code); dismiss a friend's invitation; go to share (or to the
  open room); invite a friend (with the room open, the invitation; without a room, to Share); ask to
  join a friend's open room; go to Friends with "Add friend" unfolded.

## update

- `clean_code(text)`: upper case, no spaces or dashes, at most six characters.
- `server_down(app)`: the server does not answer (the header says so in red): nothing can be opened
  or joined. `can_ask(app)`: asking to join is possible without an own room (open or opening) and
  without being in another. `friend_name`: a friend's display name ("your friend" when no longer
  listed). `take_asked(app, user)`: if `user` had been asked, forget it and say yes (the answer
  arrived).
- `update(app, msg)`: Share goes through `Navigate`, which asks at once for what can be shared;
  with the room open "See my room" works even if the server does not answer. Invite without a room
  goes to Share, which opens it.
- `room_code(app)`: the open room's code once the server created it.

## joining (`joining.rs`)

The Join card's advisory line ("Pending items. Open diagnostics", `join_advisory`: a failed Join
check and no code or join error) shows together with the reason Join is disabled, never instead
of it.

Joining errors appear under the code field, never in a dialog, on a line as wide as the card
(`ui::ticket_with_footer`, also used by the advisory line); the typed code is kept and shown in
groups of three ("W3R N7P", `grouped`; `clean_code` drops the space again on input).

- `start(app, code)`: remembers the code being joined (`State::joining`) and starts the guest
  screen; used by Join and by accepting an invitation.
- `on_failed(app, failure)`: `Event::JoinFailed(JoinFailure)` closes the guest screen, puts the
  code back in the field and keeps the failure (`State::join_failure`); `sentence(failure)` is at
  most 8 words: "No room with that code.", "That room is full.", "The server isn't answering.",
  "The server's identity changed." (an expired code reads as no room: the server cannot tell).
  Typing clears it.
- Identity changed shows the sentence only, as on Android: no button. The new identity is
  trusted by signing in to the server again: Settings → Server and network → "Change server" (or
  Account → "Change server") opens the server list; choosing the same server probes it, and a
  certificate the system does not trust shows the "Trust" step with its fingerprint; signing in
  pins it on the saved server (`remember_server`).
- `on_event(app, event)`: notes what home needs from the events (called by `App` before handling
  them). New friend requests drop into the tray and the gone ones are forgotten; those of the first
  list were already there and show still. If the asked friend closes the room or disconnects there
  is nothing left to wait for. The waiting room only sends join requests: an error of its own counts
  them as lost.

## time

- `received_at`: when an invitation arrived (if unknown, now: the count starts on seeing it).
  `prune_times`: forgets times of invitations that are gone. `start_leaving`: an invitation starts to
  fold away. `exit_duration`: how long a leaving entry takes to fold.
- `tick(app)`: expired invitations fold and disappear, and unanswered join requests count as lost
  (with a notice).
- `next_step(since, now, step)`: the next multiple of `step` from `since` after `now`.
- `next_tick(app)`: when the next `Tick` is needed: at each invitation expiry, when leaving entries
  finish folding and, with home in view, when the countdown changes (always after `now`). The
  friends "updated … ago" shows on hover and asks for none.
- `entered` / `left`: how far a tray entry that arrived (or began to leave) at `since` is through its
  entrance (or exit), 0 to 1, with its curve. `animating(app)`: something in the tray moves (an
  entry dropping or folding) with home in front.

## presence

- `sorted_friends(friends)`: list order: online first, among them those with an open room, and by
  name within each group (the id breaks ties so the order does not jump).
- `activity_badge(friend)`: offline, available, in their room or playing in one.
  `activity_text(friend)`: the same in words (the badge text). `on(msg)`: wraps a home message.

## view

- `view(app)`: share (the big block, with your room's seat row) and join with a code (a ticket) on
  top; the tray and who is online below. What prevents using the server goes at the very top; the
  notices that are not urgent (new version, relay) at the end. The two blocks go side by side (3/5
  and 2/5, equally tall) while the code ticket fits comfortably; in a narrow window one above the
  other. `content_width`: the logical page width with the current window.
- `notices(app)`: home notices outside the tray (nobody's, they do not expire): the one that explains
  why sharing and joining are not possible (different versions with the server or, otherwise, the
  server offline, with diagnostics one click away) at the top; the others (new version, relay use) at
  the end. When the app is the old one, its notice already carries the new-version action (a failure
  is explained apart). Being inside someone else's room is said by the share block itself.
- `block_header`: title and explanation of a top block. `reason(why)`: the caption with an info icon that
  says, next to a disabled control, why it is disabled (at most 8 words). `block_height`: the
  height of a block of `ui::equal_height_row` (the real one fills the row; the measuring copy
  shrinks). `block_filler`: what separates a block's top from its foot (a growing gap when the block
  fills a given height, nothing otherwise). `spaced`: content with air above.
- `share_block` (`view/share.rs`): without someone else's room, share the screen with the own room's
  seat row in the middle (while the screen is shared, the live label beside the title and the
  card's 1.5 px live border, as `docs/development/design-components.md` sets) and its state in words and the main button at the foot; inside someone
  else's room it says where you are and offers to go back. `room_state(app)`: the own room's lamp and
  sentence (closed, opening, open). `room_seats`: the "your room" seat row with each name below,
  yours first as "You"; closed, the others free and numbered (a free seat is someone you can invite);
  open on this computer, who is really there with the lamp of their link (green direct; amber relay
  or connecting) and the ring of who speaks, then free seats up to the row.
- `code_input`, `join_ticket` (`view/join.rs`): the code field (the usual text field with large
  semibold text, like the code in the room, read letter by letter); joining as a ticket: title and
  field in the body, then the stub with "Join", off until the code is whole and belongs to a room,
  normal (Share is the view's only primary). Title and explanation take one fixed-height line each so the field always sits
  at the same height; the ticket margin plus what the side block lacks keeps both titles level; the
  stub stays at the field's height in every state; what must be said about the field (code error,
  or why "Join" is disabled: the own room open, inside someone else's room, the code not whole yet)
  goes beside it when the ticket is page-wide, below otherwise. Offline is said once, by the notice
  at the top of the page, not again beside Share or Join.
- `tray`, `tray_entry`, `enter_stub`, `ticket_body`, `invitation_ticket` (`view/tray.rs`): the tray is
  always there with its title. An entry grows and drops when arriving (`entered` 0 to 1) and folds
  when leaving (`left` 0 to 1); the space below is inside it, so folded it takes nothing. The stub's
  "Join" is disabled while the own room is open or inside another, and the ticket body says why in
  words below its detail (`busy_reason`, `with_reason`). The
  ticket body: the inviter's seat, the text and the room code in small signage. An invitation shows
  the inviter, the code, the countdown in m:ss in a fixed-width slot (it changes every second without
  moving the text) and "Join"; a leaving one has no working buttons.
- `own_rooms`, `own_room_ticket`, `request_card` (`view/rooms.rs`): the account's rooms open on its
  other devices (not the one this computer shares), each a ticket with the own seat, joined with one
  tap, kept while open; a received friend request as a row, accepted or declined without going to
  Friends (tonal: on home the accent fill belongs to Share and the tickets).
- `online_seat`, `online_now` (`view/online.rs`): a connected friend as a seat with the green lamp,
  the name below and, in words, what they do (or that their answer is awaited, or that they are
  already in your room), wrapping to two lines when needed; pressing it goes to Friends. With your
  room open "Invite" is one click away below (off while the room opens without a code). Without
  server connection the lamp goes off and the row says how old it is. Without friends yet, what to
  do, with the button beside it.

## files

All under `apps/desktop/src/ui/screens/home_page/` (the module stays `home`; the directory is named
so that no path looks like a personal folder). `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `state.rs` | Constants, `Leaving`, `State`, `Msg` |
| `update.rs` | `clean_code`, `server_down`, `can_ask`, `take_asked`, `update`, `room_code`, `on_event` |
| `joining.rs` | `start`, `on_failed`, `sentence`, `grouped` |
| `tick.rs` | Invitation times, `tick`, `next_tick`, entry motion, `animating` |
| `presence.rs` | `sorted_friends`, `activity_badge`, `activity_text` |
| `view.rs`, `view/*.rs` | `view`, notices and block helpers; share, join, tray, rooms, online |
| `shots.rs` | Screenshot scenes (`home*`) |
| `tests.rs`, `tests/*.rs` | Unit tests of private items |

## tests

- Unit (private items): `home_page/tests/tray.rs` (own room on another device, invitations join,
  dismiss, count down and restart, friends update time), `tests/asks.rs` (activity, asking to join,
  expiry, the asked host's invitation, declines), `tests/page.rs` (share, invite, server down, add
  friend, own room state), `tests/joining.rs` (a refused join comes back home with the code and one
  line; typing clears it; a changed identity shows only its sentence; the advisory line stays beside
  the reason Join is disabled).
- Integration (public API): `apps/desktop/tests/home_codes_and_friends.rs` (room codes are cleaned
  and validated; friends sort online first, open rooms first among them, then by name).

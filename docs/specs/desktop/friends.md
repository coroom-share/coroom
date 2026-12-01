# coroom desktop: friends (`ui::screens::friends`)

## overview

Friends: the rail page with the full list **by state** (in their room, playing, online and, folded,
offline), the pending requests and "Add friend". Items carry no doc comments: documentation lives
in this spec.

A friend who changes state changes group. Each group is a grouped list with its title (the state, in
words) and how many there are; each person, their seat with the lamp (green, online; grey, offline),
their name and their button, in a slot as wide as the widest variant: the name does not reflow when
the state changes. Inviting and asking to join a friend's room belong to home (`home::Msg`), which
also shows the received requests in its tray.

## state

- `GROUP_GAP`: air above each group of the page (more than under its title).
- `State { adding, add_name, add_error, busy, show_offline, offline_at }`: the "Add friend" field is
  unfolded; the name being typed; the error asking for it; waiting for the server; offline friends
  unfolded; when they were unfolded or folded (for the motion).
- `Msg::{ToggleAdd, AddName, Add, Accept, Decline, Remove { user, name }, Reload, ToggleOffline}`:
  unfold or fold the "Add friend" field; the name; send the request; accept a request; decline or
  withdraw a request; remove a friend (asks to confirm); reload; unfold or fold the offline group.

## update

- `update(app, msg)`: an error of another operation (accept, decline) does not stay under the field.
- `on_changed(app, result)`: a friendship change finished (seen before `App`, which clears the
  field): on success the field folds; on failure with the field folded (accept or decline) the reason
  goes to a toast, because under the field it would not be seen.
- `offline_shown(app)`: how unfolded the offline group is (0 folded, 1 open), with its curve.
  `animating(app)`: the offline group is unfolding or folding.

## groups

- `Group::{Hosting, Playing, Online, Offline}`: the groups of the list in page order: with their room
  open, in someone else's room, online without a room, offline (folded). `Group::ALL` holds the four in
  page order; `Group::of(friend)` gives a friend's group; `title()` its state in words.
- `group(friends, group)`: the friends of a group, by name.
- `summary(friends)`: "3 online". `updated(app)`: "updated 1 min ago", on hovering the count (it does
  not change while looked at). `last_known(app)`: when the last thing known about friends dates from,
  to say it without server connection: like `updated` but without "just now", which contradicts
  "offline" beside it. `on`, `on_home`: wrap a friends or home message.

## view

- `view(app)`: the page. How many are online with their lamp and, on hover, when it was updated;
  without server connection the lamp goes off and the date reads beside it (it is the last thing
  known). The add field and the requests keep their place even when absent (with the space above
  inside them): an arriving request moves neither the list nor its menus.
- `nobody_yet`: without friends yet, a row of free seats, what to do and the button that does it.
- `groups`: the groups by state; each is always among the children (empty, a gap), so a friend who
  changes group does not move the others' state. `group_title`: the state in words and, secondary,
  how many.
- `offline_group`, `add_friend`, `seat` (`view/lists.rs`): the offline group's title is a button that
  unfolds it, with the foldable list below; no left margin, so the title lines up with the other
  groups. The unfolded "Add friend" field; with an error below the field, the button stays at the
  field's height. Someone's seat in a list row, with the lamp of their state when known.
- `requests`, `action_samples`, `friend_row` (`view/rows.rs`): pending requests, received (accept or
  decline) and sent (withdraw). The buttons a row can carry, to measure the slot. A friend row: the
  seat with the lamp (green online; grey offline), name, username, "Invite" (or "Ask to join" when they
  have a room open and here there is none; nothing when offline) and remove; their state in words is
  the group title. Without server connection nobody is known to be online: all grey.

## files

All under `apps/desktop/src/ui/screens/friends/`. `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `state.rs` | `GROUP_GAP`, `State`, `Msg` |
| `update.rs` | `update`, `on_changed`, `offline_shown`, `animating` |
| `groups.rs` | `Group`, `group`, `summary`, `updated`, `last_known` |
| `view.rs`, `view/*.rs` | `view`, nobody yet, groups and titles; offline group, add field, seats; requests and friend rows |
| `shots.rs` | Screenshot scenes (the page, "Add friend" unfolded, no friends yet) |

## tests

- Integration (public API): `apps/desktop/tests/friends_page.rs` (adding friends validates and
  reloads, and an add error shows under the unfolded field; errors with the field folded go to a
  toast; removing asks first). The screen has no private-item tests.

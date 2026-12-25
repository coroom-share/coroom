# coroom desktop: application state (`ui::app`)

## overview

`App` is **pure**: `App::update` reduces a `Message` to new state and returns the `Effect`s the rest
of the program must perform (call the API, open a room, save settings, go full screen…);
`App::view` draws the state. Each screen's logic is therefore tested without a window or network,
and screenshots use sample data. `ui::backend::Backend` performs the effects and returns their
results as `Message::Event`; `ui::runner` owns the window, keyboard and mouse. Items carry no doc
comments: documentation lives in this spec.

| File | Holds |
|---|---|
| `app.rs` | `App` (settings, system appearance, fonts, theme and the dark palette for what floats over video, page and its history, window size and `scale` (physical pixels per logical one), screens' states, chat, notifications, avatars, server status, pending settings save, dialog, full screen, occlusion, the clock, draw times, version notice, video support), ids and constants, `quality_tone`, `quality_label` and `quality_description` (a `QualityLevel` said from the catalogs: `host-quality-*`, `quality-description-*`; the session's English `label` and `description` stay for logs) |
| `state.rs` | `VideoSupport` (4:4:4 and HDR codecs this computer encodes and decodes, whether the window presents HDR), `UpdateState`, `AccountInfo`, `host_of`, `Invitation`, `Load<T>` (idle, loading, loaded, failed with the cause), `Page`, `PageChange`, `ServerStatus`, `Screen`, `Shortcut` |
| `event.rs` | `Event` (everything from the network or a session, sent by the backend), `AudioDevice`, `MicTest`, `MicTestError`, `HostVoice` |
| `message.rs` | `Message`, `HostRequest`, `Toast`, `Dialog`, `GuestEnd` / `EndKind` (taken from the session error kind, never its text: kicked, closed by the host, network, other) |
| `effect.rs` | `Effect` |
| `reduce.rs` | `App::new` and `App::reduce` |
| `flow.rs` | the update entry point, settings saving, toasts, role changes, page and overlay entry |
| `frame.rs` | theme, motion, what the window must do (refresh, pointer, idle inhibit, backdrop) and ticks |
| `versions.rs` | new-version checks and the protocol mismatch notice |
| `navigation.rs` | navigation, history, server switching, dialogs' confirmation |
| `shortcuts.rs`, `dispatch.rs`, `dispatch_later.rs` | global shortcuts and event dispatch |
| `view.rs`, `header.rs`, `rail.rs`, `rail_footer.rs`, `dialog_view.rs`, `night.rs` | drawing |

## pages and navigation

- Pages under the header are the rail's destinations, in rail order: Home (share, join by code,
  the tray and who is online), Friends (the list by state, requests and "Add friend"), Room
  (without a room, Share to prepare it; open, the room itself), then Settings and Account at the
  bottom. A new page slides in from below when it is lower in the rail than the previous one, from
  above otherwise: 36 px to its place, drawn offset only (clicks go to what is seen).
- `Alt+←` or the mouse back button goes one level back: on the sign-in steps, the previous step
  (from sign-in to the server list and, after "Switch server", to the open account); on pages, the
  previous one without repeating destinations (up to `HISTORY`, 16), ending on Home. With a dialog,
  diagnostics or the chat image viewer on top nothing happens: `Esc` closes it first.
- `Ctrl+1/2/3` go to Home, Friends and Room; `Ctrl+,` to Settings (only with the rail); `F11` full
  screen; `Ctrl+Q` quit; `Esc` closes the top layer, one at a time: the dialog, diagnostics, the chat
  image viewer, "Add friend". With a dialog on top nothing moves underneath; without a session neither.
- Navigating never closes the room: it stays open on every destination and "Room" returns to it.
  In someone else's room, "Room" is their video; leaving it for another page keeps voice, sound and
  video but stops sending keyboard, mouse and gamepads (`video_in_front` is false); the pointer
  returns if it was immersive, the chat field releases focus and the sound menu and the image viewer
  close. Returning
  shows the bar and, with the panel on the chat, marks what arrived as read.
- Switching server goes back to the server list (closing the room, after asking); the account
  stays open, so "Back" returns to it and choosing a server with a saved session signs in without
  the password.
- A role change (the room is handed to you or by you) changes the rail and header and a toast says
  what happened.

## the window's needs (`frame`)

- Effective mode, accent and motion combine the settings with the system's appearance; motion is
  computed when asked, so a change applies from the next frame.
- `keeps_refresh`: the window draws at every monitor refresh in a full-screen voice-only room
  (nothing shared or video off); with adaptive sync the monitor otherwise drops to the bottom of
  its range and the system pointer moves at that rate. With video, the video sets the pace.
- `hides_pointer`: full screen with the video in front, once the still mouse hid the bar.
- `wants_idle_inhibit`: with the guest's video in front and on while the host shares, or with the
  own room sharing: someone watching or playing with a gamepad does not touch keyboard or mouse,
  and a locked session would capture the lock screen.
- `backdrop`: the video's background with the video in front, the window's otherwise.
- At rest no frame is requested: while something moves the compositor paces frames
  (`ui::pacing`) and the app's next deadline is never a guessed frame. When a tick is already due,
  the next `Tick` takes it and stops (never a loop).

## settings, toasts and dialogs

- A settings change is saved on the first `Tick` after `SETTINGS_SAVE_DELAY` (600 ms): a burst of
  changes is one write. Leaving or signing out saves at once.
- Toasts enter from below with a slight bounce, leave to the right and fold while leaving so the
  ones above slide down; at most three at once; without animations they go at once.
- Dialogs: remove a friend, kick a guest, stop sharing, leave a room, sign out, quit with a room
  open or as a guest, switch server with a room open, remove a server, unlink a device, the guest
  session ended (title and reason), hand the room over (host) or receive it (guest), and a peer's
  safety number. Closing the hand-over offer (Esc, click outside) declines it, so the host does not
  wait. A dialog, diagnostics or the chat image viewer on top enters with its own curve.
- `JOIN_REQUEST_TTL` (60 s): how long a join request without an answer lasts ("Asked…" on Home, the
  requester's card on Share).

## events

Events reach notifications (sounds look at the event before the screens consume it), Home (when
invitations arrive and the friends list changes), chat and diagnostics (before the screen that may
close the session). Missing avatar versions are requested as events carry them. A disconnected
friend has no activity; a repeated request does not notify again; an invitation answering a join
request joins at once; with the server back, the protocol notice goes away.

## versions (`versions`)

- The automatic check runs on the `Tick` when due (if enabled); its result is stored and schedules
  the next; a manual check always answers with a toast and an error does not erase what was known.
  With "Check for new versions" off everything is off; a manual check then only answers.
- With a room open (own, also opening, or someone else's, also waiting to join) the new version is
  not downloaded nor restarted: the download pauses and resumes when it closes; reports from a
  previous download change nothing. "Update automatically" off leaves only the notice and drops
  what was downloaded. A release without the package yet is checked again before the interval.
- A server that rejects the protocol is asked which one it speaks to explain who must update:
  once per streak of rejections (the lobby retries every few seconds) until the server answers
  again. When the app is the older one and no new version is known, an extra check runs, at most
  once per hour (`EXTRA_CHECK_BACKOFF`).

## drawing

- The rail on the left, top to bottom; the page header and the page (sliding in on change) on its
  right, clipped so it never draws over the header or rail. A thin line at the very top keeps the
  header from merging with a system title bar; `HEADERBAR_HEIGHT` aligns the title with the brand
  mark and the header's bottom line with the first destination.
- Header: the page title (26, semibold) and the server pill with its lamp and latency (a click opens
  diagnostics). The pill keeps the widest width it has shown while it stays, so it never jumps; the
  open room has its own title in the page and the header then shows the destination small.
- Rail: Home, Friends and Room on top; Settings and Account at the bottom and, with a room open,
  the microphone and pending join requests above them (`rail_footer`, fixed-size boxes so a change
  moves nothing). The account is the own seat with the server connection lamp. "Room"'s red live
  dot pulses once when sharing starts and then stays still, in a fixed box. Next to the guest's
  video the rail uses the dark palette (`Night`, which only swaps the palette and keeps the
  content's tree, so adding or removing it loses no state) and sits on the same pixel, so nothing
  moves between the video and Home.
- With the video in front the root is transparent: the compositor puts the video under the UI.
  The chat image viewer draws above any screen, always with the dark palette; then the toasts,
  diagnostics and, above everything, a dialog.
- `PAGE_ID`, `RAIL_ID`, `RAIL_MIC_ID`, `RAIL_ACCOUNT_ID`: ids the tests measure to prove nothing
  moves.

## public helpers

Tests are under `ui::app::tests` unless the path starts with `tests/` (integration tests).

| Item | What it does | Test |
|---|---|---|
| `App::mode`, `App::accent` | the theme mode and accent: the settings' choice, or the system's for "system" | `the_theme_follows_the_system_unless_chosen` |
| `App::refresh_theme` | rebuilds `theme` and the dark palette from `mode` and `accent` | same |
| `App::sharing_screen` | a room is open and its source is not "Nothing" | `tests/host_room.rs::a_closed_source_leaves_a_voice_room` |
| `App::feeds` | the video feeds the compositor draws: the guest's, then the host preview | `items::the_window_composes_the_guest_and_preview_feeds` |
| `App::room_open` | a room is open here, as host or guest (updates wait for it to close) | same; `extra::updates_wait_for_the_room_to_close` |
| `App::in_room_as_guest` | a guest session that is not the local `probe` | `items::the_window_composes_the_guest_and_preview_feeds` |
| `App::schedule_update_check` | due and allowed (settings, not disabled by the environment): the next `Tick` checks | `more::update_checks_are_scheduled_and_answered` |
| `App::check_updates` | `[Effect::CheckUpdates]` unless one is running or (not manual) checks are off | same |
| `App::extra_update_check` | one extra check when the server is newer, at most once per backoff, none with a release known | `extra::protocol_rejection_explains_who_is_behind` |
| `App::update_commands` | turns updater commands into effects, saving pending settings before `Restart` | `extra::updates_wait_for_the_room_to_close` |
| `App::settings_changed` | marks settings dirty (saved later, once per burst); no effects | `extra::settings_are_saved_once_after_a_burst_of_changes` |
| `App::flush_settings` | `Some(Effect::SaveSettings)` if dirty, clearing the mark | same |
| `App::toast` | adds a toast (at most three; an error also cues the error sound) | `rest::toasts_expire` |
| `App::live_pulse` | progress 0..1 of the live dot's single pulse; `None` at rest or with reduced motion | `items::the_live_ring_pulses_once_after_going_live` |
| `App::page_offset` | vertical offset of the entering page: positive from below, negative from above, 0 at rest | `items::pages_slide_in_from_their_side` |
| `App::preview_visible` | the host preview is on screen (Room page, window shown) | `items::the_preview_visibility_is_only_said_with_the_room_open` |
| `App::preview_visibility` | `Effect::PreviewVisible` with that state, only with a room open | same |
| `App::server_online` | whether the server answers: `Some(false)` while the host shows a server notice (lost or unreachable), else the last status; the pill and your lamp read it | `host/tests/alert.rs::the_server_pill_agrees_with_a_server_notice` |
| `App::own_lamp` | the account's lamp: success online, neutral offline, none unknown | `items::the_own_lamp_follows_the_server` |
| `App::server_badge_text`, `App::server_badge`, `App::server_tone` | the header pill: host and its state in words, `· N ms`, "· checking…" before the first answer, "· offline" or, amber, "· incompatible version" when the server answered with another protocol; its lamp green while the server answers, neutral while checking or offline (as your seat) | `rest::the_server_badge_shows_host_and_rtt`; `tests/pills/main.rs::pill_content_is_centered_and_the_server_pill_keeps_its_width` |
| `App::page_title`, `App::page_subtitle` | the header title ("Share" or "Room" by state); a subtitle only on Settings | `more::the_room_stays_open_across_destinations`; `items::only_settings_has_a_subtitle` |
| `Load::loaded`, `Load::is_loading` | the loaded value, if any; whether a load is running | `items::loads_pages_and_ends_say_what_they_hold`; `tests/account_page.rs::opening_the_account_loads_the_devices_once` |
| `Page::order` | the rail position (Home 0 … Account 4), which decides the slide direction | `items::loads_pages_and_ends_say_what_they_hold` |
| `GuestEnd::other` | an end of kind `EndKind::Other` with its text | same |

## tests

`app/tests.rs` and `tests/{more,extra,rest,items}.rs`: shortcuts, history and `Esc` layers, the room
staying open across destinations, the hand-over notice, version checks and downloads with a room
open, the protocol notice, the server badge, toasts, settings bursts and no redraws at rest.

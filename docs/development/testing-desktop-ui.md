# Desktop tests: shared helpers, chat, interface and repository checks

What the comments of these tests used to explain. The tests live in `apps/desktop/tests/`; a
binary that outgrew one file is a directory (`tests/<name>/main.rs` plus modules) so its name, and
the nextest groups in `.config/nextest.toml`, stay the same.

Every interface test below draws real widgets with `iced_wgpu` through `ShotRenderer`. Without a
graphics adapter (not even `lavapipe`) it prints why and returns, like the screenshot test.

## `tests/common` (shared helpers)

Loaded with `mod common;` (or `#[path = "../common/mod.rs"] mod common;` from a directory binary).
`mod.rs` only re-exports; `host.rs` is separate and loaded with `#[path = "common/host.rs"]`.

| Module | Items | Notes |
|---|---|---|
| `server` | `TestServer`, `Account`, `DEV_TOKEN`, `PASSWORD` | real `coroom-server` |
| `calibration` | `load_factor`, `encode_calibration`, `REFERENCE_ENCODE(_MS)`, `CALIBRATION_FRAMES` | load factor |
| `stall` | `StallWatch`, `stall_watch`, `stalled_between` | system stalls |
| `noisy` | `NoisyCapturer` | synthetic source with noise |

- `TestServer` runs `coroom-server` in its own runtime on ephemeral `127.0.0.1` ports, with a
  self-signed certificate pinned by fingerprint, TCP TLS and a temporary SQLite. `start()` enables
  accounts and creates the administrator (`setup`); `start_dev()` accepts `DEV_TOKEN` without an
  account. `url` is `https://127.0.0.1:<port>`, `trust` the fingerprint, `runtime` also hosts the
  tests' proxies.
- `config()` creates a new user (`jugadorN`, display name `Jugador N`, numbered from 1 in creation
  order), logs it in from a new identity (device challenge) and returns an `Account`: the linked
  identity, the `RemoteConfig` with its session token, the user id and the username. `Account`
  derefs to `RemoteConfig` (`account.force_relay = true` works). In dev mode it returns a new
  identity with the dev token and username `development`. Other tests assert on these names.
- The remote config never asks the test environment's router to open ports (`port_mapping` off).
- `session(account)` is the app session (`coroom_desktop::account`) as `coroom login` leaves it;
  `befriend(a, b)` makes two accounts friends; `api()` is an API client without a session.
- `DEV_TOKEN` and `PASSWORD` are fictitious.
- `load_factor()`: how long this environment takes to encode `CALIBRATION_FRAMES` (30) synthetic
  640×360 frames with OpenH264 in debug (the test profile), against `REFERENCE_ENCODE` (120 ms, the
  reference development machine unloaded). Measured once per process, clamped to 1..=3.
  Load-sensitive tests multiply **wall-clock** bounds (gaps, |A−V|) by it, never correctness bounds
  (frames delivered, silences): on the reference machine the bar is the designed one, on a shared
  runner twice as slow twice the gap is allowed. Above 3 the environment cannot measure time and
  the factor stays at 3 (the test may fail, and should).
- `stall_watch()` starts once per process a thread that sleeps 2 ms in a loop and records when it
  wakes more than 20 ms late. In the test VM (and CI runners) the whole process sometimes stops for
  hundreds of milliseconds, host capture included; stall tests subtract that time with
  `stalled_between(from, to)`. `TestServer` starts the watch.
- `NoisyCapturer` adds noise to every synthetic frame: the flat pattern compresses so well that it
  never reaches a high bitrate. The noise is computed once and each frame uses it shifted.

## `chat` (end-to-end room chat)

In-process, all on `127.0.0.1`: real server with accounts (the host is `Player 1`, guests
`Player 2`, `Player 3`… in creation order), host with a small synthetic video (320×180, 15 fps)
and windowless guests. Tests run one at a time (`serial()`); each step waits at most 20 s.

- `messages::a_…`: messages from host and guests reach everyone in the same order, with the author
  and the time the host stamps (the author gets its own with `own`), also in the waiting room
  before any video: the first guest probes quality for 30 s before asking for video, so no slow
  runner sees video before the message. The host fixes the order: its own message may overtake
  guests' messages still on the way, but the order no longer changes once distributed. Text is
  validated before it leaves (empty, more than 2000 characters); only the host clears the chat.
- `history::b_…`: a late guest gets the history, only the last 50 when there are more
  (`proto::control::CHAT_HISTORY_MAX`). The rate limit (10 every 10 s) is rejected locally with
  "You are going too fast" and what it lets out arrives whole (52 messages in two rounds). Clearing
  reaches everyone and leaves the history empty for whoever joins next.
- `kick::c_…`: a kicked guest neither receives nor can decrypt what is written afterwards (new MLS
  epoch: the old key cannot open what the new one seals) and what it wrote stays in the history.
- `images::c_…`: a still picture and an animation from a guest and a still from the host reach
  everyone byte for byte, with the caption trimmed and the announced size and preview; who
  receives sees it arrive from zero. A late guest gets the three with the history and fetches
  them; clearing the chat leaves nobody a picture. Run directly and with the guest on the relay.
  Pictures are noise (`pictures::picture`), so their size is known, and one hand-made two-frame GIF.
- `image_limits::c_…`: a file over the limit, bytes that are not the kind they claim and a caption
  over 2000 characters are refused before anything leaves, on host and guest; the ninth picture in
  a minute is refused with the wait, and the eight that left arrive in the order sent.
- `image_asked::c_…`: of a history with nine pictures a late guest brings the newest eight by
  itself; the oldest waits until it is asked for, says so first, and then arrives.
- `image_console::c_…`: the host's console sends a file by path with a caption, the guest's
  saves it by the identifier its chat line prints, never over a file, and says when it knows no
  such picture; a cancelled picture never arrives, and the one sent after it does.

## `focus` (keyboard focus order)

With the screenshot scenes (`ui::shots::scenes`, light), walks focusable fields as the window does
with `Tab` (`focus_next` from `iced`, the logic in `runner.rs`) and checks on every screen that:
`Tab` visits every field in reading order (top to bottom) and wraps to the first, `Shift+Tab` the
reverse (the wrap is done by `ui::focus`: `iced` leaves the window unfocused after the last field);
every field has its own id (used to focus it when the screen opens and to restore focus); the
order matches the expected one on form screens. In `iced` 0.14 only text fields are focusable:
buttons work with the mouse, `Enter` in a field (submits the form) or shortcuts (`Ctrl+,`, `Esc`,
`F11`…). `iced` 0.14 does not expose the accessibility tree (AccessKit) either: screen readers do
not see the window.

## `menu` (drop-downs pick on release)

Drop-downs (`coroom_ui::widget::menu`, a room member's "More", and selects) pick when the button
is **released** over an option, not when pressed: pressing does nothing yet, releasing picks it,
pressing on an option and releasing outside picks nothing. A long select (30 options, 200 px wide)
does not fit and gets a scrollbar on its right edge (`iced`'s default `Scrollbar`, 10 px): pressing
and dragging on it picks nothing, the drag ends with the release, and afterwards a click on the
first visible option picks one further down. A menu closed by a touch outside with the button still
held does not pick on the next open. A select inside a `Collapse` (a guest's gamepad in its room
drop-down) opens and picks.

## `pills` (pill content is centred)

Measured on real pixels, the ink (dot, letters, digits) inside status badges, counters and tags has
the same margin to the pill edge left and right, and, for text with no strokes above capitals or
below the baseline, top and bottom, at scale 1 and 2 with one pixel of tolerance. Also when the
pill reserves room for a wider figure than it shows ("2 ms" in an "888 ms" pill, a room row's
latency) or the server pill after a wider reading: the slack is shared on both sides. The server
pill measures what it shows, grows with a wider reading and never narrows again.

- The pill is what differs from the canvas background (> 3 in the channel that changes most); its
  fill is the most frequent colour inside; ink is what differs from the fill by more than 64,
  searched only in the interior (the pill minus `edge` pixels of outline: corner anti-aliasing and
  the ring, if any). The canvas is 360×48 logical pixels.
- The chat unread counter uses an 8: the text is centred by its advance and a 3 or a 1 has its ink
  weighted to one side even when centred. The status sample text is all capitals; English words
  with a round letter at one end and a stem at the other (such as `ONLINE`) measure 2 px apart at
  scale 2 with Inter, so the sample uses one that is symmetric enough.
- Server pill cases are built before choosing each pass's font: mounting a scene picks Inter again.
  "after 150": `ShotRenderer::draw` lays out twice with the same interface, first at 150 ms then at
  2 ms drawn in the pill kept at the 150 ms width (`keep_widest`).
- Fonts: Inter (embedded, capitals exactly at the line centre) and, if installed, FreeSans
  (capitals above centre, compensated by `ui::cap_centered`). The font is global to the process,
  so everything runs in one test. `describe_faces` logs which faces of a family exist and which one
  actually draws a badge, so a pill off-centre on one platform shows whether the font differs.
- With `COROOM_SHOTS_DIR` every pill is saved as `pill-….png`.

## `rail` (the navigation rail pushes nothing)

With the room open, in the wide window (icons and labels) and the normal and narrow ones (icons
only), a join request or a microphone change does not move the page, the rail, its footer or its
destinations; changing destination does not move the rail either. The destinations are Home,
Friends and Room, then Settings and Account. Icons and labels keep their place in every state: no
room, room open sharing or not, and as a guest watching video or browsing other pages without
leaving the room (the guest states check the screen really is the video or not). In the wide rail
each footer row (the guest's room, the microphone, "Back to the room" or the requests) has its
icon and label centred in its height, so rows sit at a fixed pitch (button height + 2 px): checked
on the drawn pixels, as inked bands between the row above the microphone and the footer rule.

## `room` (host room rows stay put)

"People" rows always keep the same height and place whoever talks and whatever the session
reports (latency, gamepad with a note, permissions). Join requests go at the top, under the
header, visible even with a row open: all rows move down by the same amount (the tray's height)
without changing size or order, and answering them puts everything back (page scroll is anchored
to what is in view: `coroom_ui::scroll`). Drop-downs only open when the user asks; opening Bea's
row only moves the rows after it.

## `scroll` (page scroll)

`coroom_ui::scroll`: what grows above does not push what is in view (a 100 px taller banner moves
the offset by 100 px, and back), and every page returns to the position it was left at; another
page opens at the top.

## `selection` (selectable chat text)

`coroom_ui::selectable` with real mouse and keyboard events: dragging selects and `Ctrl+C` copies,
also across lines; a triple click selects the line without the line break; a click elsewhere
clears the selection; dragging from the gap right of a short line, or below the text, does not
select (selection starts on letters); a click without drag on a link opens it, starting a drag on
it selects instead; the right button copies the selection and, without one, publishes nothing (it
goes to the parent). With `COROOM_SHOTS_DIR` it saves `chat-selection.png`.

## `layers` (crate layering)

Reads every workspace member's `Cargo.toml` and fails when a crate depends on a workspace crate its
layer does not allow (`docs/development/architecture.md` §5): `proto`, `crypto` and `ui` depend on
none; `transport` only on `proto` and `crypto`; `session` only on `capture`, `codec`, `audio`,
`input`, `transport`, `proto` and `crypto`; `apps/*` only on `session`, `render`, `transport` and
`ui`. `[dependencies]`, `[build-dependencies]` and their `[target.'cfg(..)'.*]` variants count
(renamed dependencies by their `package`); `[dev-dependencies]` do not, as they are not part of the
published crate.

## `repo` (repository checks, Unix only)

Checks that are not about the app but break CI when forgotten. Unix only because
`tools/check-locks.sh` is bash (CI runs it on Linux).

- `locks_are_up_to_date`: `tools/check-locks.sh` keeps the workspace `Cargo.lock`, the one in
  `fuzz/` (a separate workspace CI builds with `--locked`) and the Flatpak `cargo-sources.json` in
  sync with the dependencies, so `cargo test` fails before a dependency change leaves one stale.
- `no_file_names_a_specific_gpu_or_cpu_model`: privacy rule; the repository is public and carries
  no data about anyone's machine. A specific GPU or CPU model identifies the owner's machine;
  families (a GPU series, a brand) are generic and fine for documenting drivers. Tracked text files
  are scanned. A model is a model brand (`RTX`, `GTX`, `RX`, `Arc A`, `Arc B`, `Ryzen`, `Core i`)
  followed by a number of three or more digits; for `Ryzen` and `Core i` a range digit alone is a
  family and a following word of three or more digits makes it a model. The test's own examples are
  split with `concat!` so that file names no model either.

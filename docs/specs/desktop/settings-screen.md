# coroom desktop: settings screen (`ui::screens::settings`)

## overview

Settings: what does not depend on a room. Items carry no doc comments: documentation lives in this
spec (the saved settings model is `ui::settings`, in `settings.md`).

Nine sections with a side navigation, each thing in a single place and with a single name:
**Server and network** (the server with its certificate, this month's relay usage, the diagnostics
and the network), **Audio and voice** (output and microphone with the live list, your voice and the
game volume), **Video** (the default quality and Advanced, and how you see the others' video),
**Room** (how the room behaves as host and as guest), **Notifications** (the volume and tone of each
notice, everything about the chat and the interface sounds), **Controllers** (the one you send and
the slot you offer), **Keyboard shortcuts** (all in one table), **Appearance** (theme, accent, font
and motion) and **About** (version, new versions and licences). The account has its own rail page
(`screens::account`); its actions (unlinking a device, viewing a safety number) are still messages of
this module (`Msg`).

Every row is alike (`setting`): the title followed by the tag of when it takes effect ("Now", "Next
room", "On joining"), the description below and the control at the end, so the controls of a group
form one column against the right edge. No row changes height when its value changes (what changes
with it sits in a slot as large as its largest variant) nor when a new device list arrives (its time
goes in an icon, with the detail on hover). Groups are separated more than each header from its list.

Every change saves itself shortly after (`App::settings_changed`).

## pages and state

- `AUDIO_REFRESH` (3 s): how often the microphone and output list is asked again while "Audio and
  voice" is open.
- `SettingsPage`: the sections (server and network; audio devices, your voice and game volume;
  default quality, Advanced and how the others' video looks; room behaviour as host and guest;
  notices with sound, chat and interface sounds; the controller sent and the slot offered; all
  shortcuts; theme, accent, font and motion; version, new versions and licences). `ALL`: all, in
  navigation order; `label()`: the name in the navigation.
- `Capture`: the shortcut being changed: a guest shortcut letter (index into `Shortcuts::letters`) or
  the push-to-talk key.
- `State`: the page; the account's devices; `coroom doctor` output (asked for and shown by the
  diagnostics; it arrives here with `Event::Doctor`); microphones and outputs (the last list that
  arrived; not emptied when asked again; a failed first list keeps its sentence, a failed refresh
  its `AudioError` for the icon); the audio list asked and not arrived; when the last answer
  arrived (list or error: the next is asked `AUDIO_REFRESH` later); when the last list arrived (in the
  list icon's detail); the last request's error when there already was a list (the previous one keeps
  showing); waiting for a key; the local port text and its error; the file picker open for this
  notice's tone (no other opens); the error of the last own-tone choice (a file that is no good or a
  failed picker), in its notice's row; the running microphone test (its last level, 0–1); hearing
  oneself during the test; the running test sounds through the output (never with a room open); why
  the last microphone test stopped.
- `Msg`: page; reload the account's devices; unlink a device (asks to confirm); always use the relay;
  ask the router to open the port; local port; view a known peer's safety number; audio output;
  microphone; as host, share the microphone with the room; as guest, push to talk (`false`: open
  microphone); the noise suppression quality (with a room open it reaches the voice at once,
  `Effect::SetNoiseQuality`, and it reaches a running microphone test); guests join muted; a
  notice's tone chosen in its picker (it plays to be heard); the file picker came back for a
  notice (a file already checked by `sound::pick_checked` in the picker task, nothing when
  cancelled, or the reason in words); hear a
  notice's tone ("Test"); notices volume (percent) while dragging and on release (one plays to be
  heard); interface sounds volume while dragging and on release ("Confirm" plays); hear an interface
  sound; forget the portal's screen permission (the system dialog will show again); desktop
  notification with the window unfocused; bubble over the video; start or stop the microphone test;
  hear oneself (or not) during it; own voice volume while dragging and on release; as guest, who
  speaks over the video; game audio volume as guest while dragging and on release; as guest, sync
  presentation with the screen refresh; as guest, software decoding; interface sounds; as guest, send
  again the last controller that connects; the slot offered first when giving a controller; change a
  shortcut; the key pressed while changing one (a `winit` name or a letter); stop waiting for the
  key; default shortcuts; theme; accent (`"system"` or a key); motion; check for a new version now;
  look for new versions periodically; every how many hours.
- `ToneOption`: an option of a notice's tone picker: a built-in tone, none, the own file already
  chosen, or choose a file (opens the picker). `Choice { value, label }`: a picker option with its
  text; `choice(value, label)`.
- `subtitle()`: the header subtitle with Settings open.

## time and requests (`tick.rs`)

- `on_open(app)`, `page_effects`: what opening Settings (or a page) asks for; the relay usage of the
  month is refreshed each time Server and network opens.
- `request_audio(app)`: asks for the audio list (unless already asked); the previous one keeps
  showing meanwhile. `audio_visible(app)`: "Audio and voice" is in view (only then is the list
  refreshed).
- `next_tick(app)`: when Settings needs the next `Message::Tick`: with "Audio and voice" open,
  `AUDIO_REFRESH` after the last answer, to ask for the list again (no text changes every second: the
  list time is in its icon's detail). Never a past time while the list is asked (no loop).
  `tick(app)`: asks for the audio list again when due.

## update

- `update(app, msg)`: what changes the settings saves them with delay (`App::settings_changed`).
  Changing the microphone keeps the running test on the new one. Releasing the notices volume plays
  the first notice that has a sound, with the new volume. Forgetting the screen permission is not a
  setting: it goes to `portal.json`, and clearing it there deletes the file. As guest the game volume
  sounds that way at once (the room panel sees it the same). Vsync applies at once (the window reads
  it from the settings). With a room open one cannot hear oneself (see `mic_test`); hearing reopens
  the test with or without the output. Motion applies at once (`App::motion` reads it from the
  settings). Enabling update checks looks right away; disabling them stops asking, stops and forgets
  the new version (also its download).
- `set_port(app, text)`: the local port: digits only, at most five; 0 or 1024–65535, otherwise the
  error and nothing saved. `set_mic_volume(app, percent)`: own voice volume, applied to an open room;
  the running test sounds with the new volume (the backend changes it live, without reopening the
  devices).
- `choose_tone(app, event, option)`: what was chosen in `event`'s tone picker: a tone (it plays to be
  heard), none, the own file from before, or choose another (opens the file picker).
- `sound_picked(app, event, picked)`: the file picker came back for `event`: the file (already checked
  off the interface thread, `sound::pick_checked`) becomes its tone and plays; when it is no good or
  the picker failed, the reason stays in its row and the setting as it was.
- `key_captured(app, name)`: the key that arrived while changing a shortcut or the push-to-talk key.

## events

- `on_event(app, event)`: results for Settings. A microphone level that arrives late, after stopping,
  is ignored. Outside "Audio and voice" the test stops on its own. If a room opened while hearing
  oneself, hearing stops (the voice would come back through the room's microphone). `on(msg)`.

## rows

- `Applies::{Now, NextRoom}`: when a setting takes effect. Only `NextRoom` carries a mark after the
  row title ("Next room", for the next room opened or joined); `Now` (also in the open room) carries
  none. `label()`: the mark, `None` for `Now`; `of_video(option)`: when a video option takes effect
  (`Video::when`). `applies_tag(applies)`: the mark, if any.
- `when_column(applies)`: the mark in a fixed-width column (empty for `Now`), for rows that carry it
  apart from the title (those of Share), where they then line up; Settings rows carry it after the
  title (`setting`).
- `ROW_ID`: prefix of each setting row id (tests measure their rectangles): prefix plus row title.
  `row_id(title)`. `NAV_ID`: prefix of each navigation entry id: prefix plus its index in
  `SettingsPage::ALL`.
- `Density::{Setting, Table}`: how roomy a row is: a setting row (title, description and control) or
  a table row (shortcuts, licences: tighter, one line each). `padding()`: the row margin;
  `text_min()`: the width the row text keeps beside its control; with less (narrow window and a wide
  control) the control goes below the text (`beside::Beside`). Tables hold more: their names are
  short and their columns must stay aligned.
- `HELP_WIDTH` (540): maximum description width, about eighty letters per line (with the control on
  the right edge an unbounded description would run across the card). `GROUP_GAP`: separation
  between groups of a section, well above a header and its list, so each header reads with what is
  below it.
- `groups(groups)`: a section's groups, one below another. `setting(...)`: the setting row, the same
  in every section: the title followed by the tag of when it takes effect, `below` underneath and the
  control at the end against the right edge. Rows of what has nothing to do with a room (`applies`
  empty: the theme, a tone) carry no tag; no row adds or removes it depending on its value.
  `applies_tag`: the tag after the title. `line(...)`: the `setting` row with all its pieces:
  `leading` before the text (a seat), `mark` after the title (the tag or a status badge), `below`
  underneath and `control` at the end, or below the text when beside it would leave it no room
  (`beside::Beside`). Its id is the title's (`row_id`).
- `beside` (`beside.rs`, `beside/widget.rs`): a row's text and its control, side by side or one below
  the other depending on room. `BESIDE_GAP`, `BELOW_GAP`: the gap to a control beside or below.
  `fits(width, control, text_min)`: whether a control `control` px wide fits beside the text in a row
  `width` px wide leaving it at least `text_min`; an empty control (the row carries its own under the
  description) does not count: the text takes the whole row. `Beside`: while the text keeps a
  readable width the control goes beside it, against the right edge and vertically centred;
  otherwise (narrow window and a wide picker or slider) it goes below the text, on the left, and the
  text takes the whole row back. The layout decides it with the control's real width, not a window
  threshold.

## texts and time

- `help`: a row description, secondary and width-capped (`HELP_WIDTH`) so it competes neither with
  the title nor runs under the control. `help_error`: the description in red (an error in the
  description's place). `note`: a footnote under a description (smaller), with the same cap.
- `varying(variants, current)`: a description that changes with the value ("Follows the system",
  "Always light"): it takes the space of the longest of `variants`, so the row does not change height.
  `steady(variants, control)`: a control that changes with the value ("Test" or "Stop") in a slot as
  large as the largest of `variants`, right-aligned: the description neither narrows nor rewraps.
- `copy_row`: a fingerprint with "Copy": monospace and in groups of four, as shown when trusting it,
  to compare by eye; it copies as is.
- `ago_secs(seconds)`: how long ago, rounded so it does not change every second (nor its width):
  "just now" during the first minute, then "5 min ago", "3 h ago", "yesterday"…

The sections (server and network, audio and voice, video, room, notifications, controllers,
shortcuts, appearance, about), the view, the screenshot scenes, the files and the tests are in
`settings-screen-2.md`.

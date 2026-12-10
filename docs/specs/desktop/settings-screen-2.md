# coroom desktop: settings screen, sections (`ui::screens::settings`)

Continues `settings-screen.md`.

## server and network (`view/server.rs`, `view/network.rs`)

- `network(app)`: the section. `ACCOUNT_SEAT` (40): the account seat in the server row.
- `server(app)`: the server: your session on it (your seat with the lamp of the server state, also in
  words after its name) with "Change server", its certificate, this month's relay usage and the
  diagnostics. The diagnostics row says what happens when the server does not answer in its
  description's place (as tall as the longest: the row does not change when it stops answering).
- `RELAY_BAR` (160): the relay usage bar width. `relay_reading(app)`: what is read from this month's
  relay usage: the sentence with the server answering, the offline one if different, and the spent
  fraction of the quota if there is one. Offline, what is known is the last thing the server said:
  it is said so (or, without data, that it cannot be checked), so it does not pass for current data.
  `relay_usage(app)`: always in view (not only near the quota); offline it reads as the last known
  value and its bar goes off; as tall as the longer of the two sentences, so the row does not change
  when the server comes back.
- `PORT_WIDTH` (140). `net(app)`: the network: forced relay, UPnP and the local port, for the next
  room. The field has no label of its own (the row's) and its error sits in the description's place,
  as tall as the longest: the row does not grow when it appears.

## audio and voice

- `room_open(app)`: a room is open (sharing or as guest).
- `mic_test(app)`: the microphone test with what is chosen now (devices, volume and noise
  quality, so it sounds as in a room). With a room open one does not hear
  oneself: what plays through the output would come back through the room's microphone, and echo
  cancellation does not know it (the others would hear echo). `start_mic_test(app)`: starts (or
  updates) the test with what is chosen now and notes whether one hears oneself.
- `switch_device(...)`: saves the chosen microphone or output and, with a room open (sharing or as
  guest), switches it there at once without reconnecting; if it does not open there, it goes back to
  `previous` (`Event::AudioDeviceSwitched`). `device_switched(...)`: the room said whether it uses the
  chosen device. If it did not open, the previous one comes back (in the settings and in the picker,
  unless someone chose another meanwhile; then that one is sent) and the reason is explained; the
  room not using that device leaves it chosen for the next one.
- `audio_error_text(err)`: an audio device error in interface words, by kind (`AudioError`): the
  device is gone, does not exist, stopped, or (unsupported, codec or audio system) a generic sentence; the raw text never reaches the screen. It is logged where the error
  arrives: the device list (`Event::AudioDevices` carries the `AudioError`), the microphone test, a
  device switch in the room, and the session's audio issues (logged by the session).
  `audio_issue_text(issue)`: the notice of a microphone or output that does not work in the room.
- `device_choices(...)`: the options of an audio picker: "System default" (saying which it is when the
  platform knows), the listed ones and, when the chosen one is not connected, it too (so it shows
  which it was).
- `devices_freshness(app)`: the device list state as an icon with the detail on hover: it updates by
  itself (and when it last did) or why it could not. No page text changes when a new list arrives.
- `audio(app)` (`view/audio.rs`): the section. Without any list (the first request failed) the reason
  goes below; with a list, a failure to refresh it shows in the header icon and the previous list
  stays. `mic_test_row(app)`: "Test the microphone" in a column as wide as the pickers and sliders
  above: the button on one side and "Hear yourself" on the other, and the level meter end to end
  below. "Test" and "Stop" in a slot as wide as the larger. With a room open one cannot hear oneself
  (the voice would leave through the output and come back through the room's microphone: echo for
  the others); the level still works. `DEVICE_SELECT_WIDTH` (280: device names are long);
  `METER_GIRTH` (8): thickness of the level and progress bars.
- `voice_options(app)` (`view/voice.rs`): the rest of "Your voice": noise suppression, always on,
  as one picker (Basic, Standard, Advanced; the help says that Standard and Advanced also remove
  typing and nearby voices, what delay they add, that Advanced uses more processor and that
  echo cancellation is always on), applied at once, also with a room open; push to talk; sharing
  the microphone. `noise_quality_label(quality)`: the word of each quality.

## video, room and notifications

- The video texts (presets, resolutions, codecs, encoders and the 4:4:4 and HDR explanations) are
  those of Share: a single source, in `host` (imported in `mod.rs`).
- `codec_dependent(app, hint)`: a video option's description by codec, as tall as the longest of all
  codecs' (changing codec does not move the page).
- `video(app)`: the quality the room opens with and Advanced (the same settings as Share, with its
  same messages: with the room open they apply the same), and how others' video looks on your screen.
  The four segments always, "Custom" included, so the picker does not change width; the picker goes
  below the description (with four segments it does not fit beside). Scaling: only "Fit" for now.
- `room(app)` (`view/room.rs`). `share_permission_row(app)`: the portal's screen permission row
  (Linux): for which sources it is remembered and "Forget the screen permission", which deletes
  `portal.json`; the system dialog will show once again.
- `tone_label(tone)`: a built-in tone's name in the pickers. `sound_texts(event)`: title and
  explanation (who hears it and when) of each notice. `tone_options(event, file)`: a notice's tone
  options: the built-in ones (its own first, "(default)"), "None", the file already chosen if any and
  "Choose a file…". `TONE_SELECT_WIDTH` (230). `sound_row(app, event)`: a notice's row: what it is and
  who hears it, its tone and "Test"; the error of the last file choice goes under the text; with the
  file picker open the tones wait (the one that comes back decides) in the picker's place.
- `notifications(app)`: the section; the tone files note sits against the last group, aligned with
  its rows.

## controllers, shortcuts and appearance

- `gamepads(app)`: what changes when going back to "The last you connect" sits in slots as large as
  its largest variant (the row does not change height). The room slots are all in view with their
  number: "The first free" and 1 to the last, in a segmented picker (four, eight at most).
- `shortcut_names()`: what each guest shortcut does, in `Shortcuts::letters` order.
  `shortcut_row(...)`: a shortcuts table row: what it does on the left and, in two fixed-width
  columns, its keys (or "Press a letter…" while changing, in accent: it is what is happening in the
  row) and "Change" or "Cancel". Keys align by their start, so "Ctrl" and "Alt" fall one under the
  other in every row, the fixed shortcuts' too. `context`: where it applies, unless the group already
  says; `capture`: how it changes (without it the shortcut is fixed). `shortcuts(app)`: all shortcuts
  in two tables by where they apply: the room's (the guest's and push to talk, which can be changed)
  and the whole app's (fixed). `shortcut_caps(letter)`, `LETTERS`.
- `appearance(app)`: "System" and the swatches, with the chosen one marked the same in both: the accent
  border or ring and a check mark.
- `chosen_accent(app)` (`view/accents.rs`): the accent chosen by hand among the swatches (`None` when
  following the system): the one in use, also when saved with its GNOME English name ("purple") and
  not with the key coroom writes. `SWATCH` (32: the whole swatch is pressed, so it does not go below
  32 px); `SWATCH_RING` (4: the chosen one's ring, its 2 px and 2 of gap; all reserve it, so choosing
  another moves none). `system_accent_chip(selected)`: "System" among the accent options: a chip
  that, chosen, takes the soft fill and accent border with the check mark; it measures the same chosen
  or not (the mark has its place), so the swatches beside it do not move. `swatch(accent, key,
  selected)`: a GNOME accent swatch with its name on hover; the chosen one carries the check mark and,
  around and apart from it, an accent ring: it stands out also when swatch and accent are the same
  colour.

## about (`view/updates.rs`, `view/about.rs`)

- `release_page(version)`: this version's release notes page.
- `updates(app)`: the text and action of each state of the new version (`screens::updates`); while
  downloading (or paused) the progress with its percentage in figures takes the action's place. Rows
  are as tall as the longest sentence that can show without more data (and the current one). With the
  switch untouchable, why goes in the description's place (as tall as the longest: the row does not
  change when "Look for new versions" is turned off).
- `AutoBlocked::{Environment, NoChecks, Msix, Unpackaged}`: why "Update automatically" cannot be touched
  (`screens::updates::auto_switch` leaves it off and disabled in these cases, in this order): the
  environment variable of a package updated by its channel; "Look for new versions" is off (nothing
  to learn about); the Windows MSIX does not install over itself; a copy built by hand or from a
  package without an update path. `ALL` (the row reserves the tallest); `of(app)`: the reason that
  applies now (`None`: the switch can be touched); `reason()`: the reason in words, with what can be
  done if anything.
- `DOWNLOAD_BAR` (200). `download_progress(progress, paused)`: the download progress: the percentage
  in figures over its bar, which goes off while paused (the row sentence says why).
- `LICENSE_WIDTH` (520). `license_row(name, license)`: a licences table row: what it is for on the
  left and its licence on the right, aligned with the others.
- `BRAND_ICON` (40). `about(app)`: what it is and which version, on the page background (not in
  another card): it is the section header, and what can be done goes in the groups below; from more
  to less: the name, the version and what it is.
- `preview_cue(app, cue)`: plays `cue` with the interface volume (even when interface sounds are off:
  it is the preview). `cue_previews()`: the interface sounds, each with its button to hear it, without
  the button's own click (only the chosen sound is heard); the ten buttons go below the description,
  across the row: beside it they do not fit without narrowing it into three lines.

## view

- `view(app)`: the navigation on the left and the chosen section on the right. The navigation sits on
  the window background (the tinted plane is only the rail) and its chosen entry carries the soft
  accent fill and the icon in accent, like the rail's chosen destination. That fill slides with a
  spring to the new one (`coroom_ui::animate::Segments`); the content changes in place, without
  moving. The dot of a server that does not answer always has its place; the chosen entry does not
  paint its background: the sliding one below does. `NAV_WIDTH` (220).

## shots

`shots.rs`: Settings scenes for screenshots: Settings open on `page` with an account, its devices and
the audio list; the last check recent (with the daily check on it cannot be weeks old); a server with
its own certificate (the trusted fingerprint shows); an accent chosen by hand (its swatch carries the
ring and the mark, and the whole window takes its tint); each state of the new version.

## files

All under `apps/desktop/src/ui/screens/settings/`. `mod.rs` holds the shared imports (including the
`host` video texts) and re-exports; child modules use `super::*`.

| File | Responsibility |
|---|---|
| `pages.rs` | `AUDIO_REFRESH`, `SettingsPage`, `Capture` |
| `state.rs` | `State`, `Msg`, `ToneOption`, `Choice`, `subtitle` |
| `tick.rs` | `on_open`, `request_audio`, `next_tick`, `tick` |
| `update.rs` | `update` |
| `picks.rs` | `choose_tone`, `sound_picked`, `key_captured`, `set_port`, `set_mic_volume` |
| `events.rs` | `on_event` |
| `rows.rs` | `Applies`, ids, `Density`, `groups`, `setting`, `line` |
| `beside.rs`, `beside/widget.rs` | `Beside`, the text-and-control layout widget |
| `texts.rs` | `help`, `note`, `varying`, `steady`, `copy_row`, `ago_secs` |
| `audio_devices.rs` | Microphone test and device switching |
| `audio_texts.rs` | Audio error and issue texts, `device_choices`, `devices_freshness` |
| `view.rs`, `view/*.rs` | `view` and one file per section (see `settings-screen-2.md`): server, network, audio, video, room, sounds, notifications, gamepads, shortcuts, appearance, accents, updates, about |
| `shots.rs` | Screenshot scenes |
| `tests.rs`, `tests/*.rs` | Unit tests |

## tests

All unit tests (they use private items): `settings/tests/saving.rs` (forgetting the share permission
clears the tokens file; every change is saved after a delay), `tests/mic.rs` (the microphone test
follows the volume and the noise quality and never hears itself in a room; its failures are explained; a device that does
not open in the room is reverted and explained; audio issues in the room are explained),
`tests/tones.rs` (notification tones are chosen, picked and tested; a picked tone is not read on the
interface thread; every notification offers every tone), `tests/pages.rs` (actions ask for what they
need; shortcuts are captured and must not collide; audio devices refresh every three seconds while
open; opening the server section asks for the relay usage; a missing device stays visible),
`tests/layout.rs` (sections in order; a wide control goes below its text only without room; the
auto-update switch says why it cannot be changed; offline relay usage reads as the last known; the
marked swatch is the accent in use; every setting has one name; video and game audio apply in the
open room; the codec hints match Share). Integration, drawn with `iced_wgpu` over the screenshot scenes (shared helpers in
`apps/desktop/tests/common/settings.rs`; without a graphics adapter, not even `lavapipe`, they are
skipped, like the screenshot test):

- `apps/desktop/tests/settings_sections.rs`: the nine navigation entries are in their order, top to
  bottom; a click on each opens its section, and each section draws its rows (with one row it must
  have according to this spec); the navigation does not move when the section changes.
- `apps/desktop/tests/settings_rows.rs` (four tests, one per group of pages, so none nears the
  time limit on a slow machine): no row changes its rectangle (neither height nor place) when
  a value changes, when something starts or stops (the microphone test, changing a shortcut), when an
  error appears in its place or when a new device list arrives. Row ids are read from `Id`'s `Debug`
  text, which `Id` does not otherwise expose.

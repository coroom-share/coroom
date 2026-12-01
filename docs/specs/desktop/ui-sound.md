# coroom desktop: notifications, sounds and tones

Items carry no doc comments: documentation lives in this spec.

## which notice sounds (`ui::notify`)

| Event | Notice | Who hears it |
|---|---|---|
| A guest joins (`GuestJoined`) / the room list grows | Someone joins | everyone but who joins |
| A guest leaves without being kicked / the list shrinks / the host closes | Someone leaves | everyone but who leaves |
| Another's message with the chat closed or unfocused (`chat::arrived`) | Chat message | everyone but the writer |
| "Ask to join" with the room open on this computer | Someone asks to join | only the host |
| An invitation, or the offer to take over the room | You are invited | the recipient |
| The invitation answering "Ask to join" | You are let in | who asked |
| The host confirms the room is yours (`MoveToRoom` with your code) | You are now the host | the new host |
| A new friend request | Friend request | the recipient |

What one does oneself makes no sound: joining (the room's first list), kicking, handing over or
closing (those who leave because of it), one's messages. Neither does the room change on a hand-over:
in the old room nobody's leaving sounds while one leaves too, and in the new room the arrival of
those coming from the old one does not sound (`State::handed_over`, by user; emptied when the new
room ends; user 0, development mode, is never told apart). Requests already in the friends list at
sign-in do not sound; a new one sounds once, live or on reload. Notices coalesce: one does not sound
if another of its priority or higher sounded in the last `COALESCE` (1 s,
`SoundEvent::priority`), so five joining at once sound once and a join request is never hidden by
an arrival. A notice set to "None" or with zero volume does not sound nor take another's slot.
`on_event` runs before the screen processes the event (it still sees, for example, whether one had
asked to join whoever invites).

## where and what (`ui::sound`)

- Notices play on the output chosen in "Audio and voice" (the system's if none or gone) through the
  room's playback (`coroom_session::audio::playback_sink`: PipeWire on Linux, WASAPI on Windows), so
  they **never reach the room**: the game audio the host sends excludes coroom's streams (PipeWire
  per process and by `node.name = coroom-…`, WASAPI by a loopback excluding this process).
- What plays: a built-in tone or a chosen file. A WAV (PCM 8/16/24/32 or float 32/64, also
  `WAVE_FORMAT_EXTENSIBLE`, any rate) is read by coroom and plays like the built-ins with the
  notices' volume, as stereo 48 kHz (first two channels; mono duplicated; linear resampling). On
  Linux other formats (OGG, FLAC…) play through `pw-play` or `paplay` marked as coroom's, with the
  chosen output and volume. On Windows only WAV. A custom file plays at most `MAX_CUSTOM` (3 s,
  with a fade when cut); a missing or unplayable file falls back to the notice's built-in tone.
- Playback keeps the output open until the device says the last sample was heard, never cutting
  the tail. `read_wav` checks the header (`RIFF`…`WAVE`) and size (at most `MAX_WAV_BYTES`, 16 MiB)
  before reading the rest; `WavError` says why not. `check_tone` validates a chosen file.
- The picker: the `FileChooser` portal on Linux (also in Flatpak), `IFileOpenDialog` on Windows
  (WAV only). `pick_checked` returns the checked file or an error in words for the notice row (a picker
  failure gives a short sentence; its raw text goes to the log);
  `file_uri_to_path` decodes `file://` URIs (`%XX` included; `None` for non-local ones).
- Nothing of this runs on the UI thread: `play` and `pick_checked` run in backend jobs and block.

## built-in tones (`ui::tones`)

Synthesized (no files with anyone's rights): short bell or marimba notes (a few partials with
exponential decay, higher partials fading sooner), from G4 to G6, clear on laptop speakers and not
annoying on headphones. Each says something by its shape: two rising notes (someone joins), two
falling (someone leaves), three bells (you are invited), a knock (join request), a warm chord (you
are the host)… `Builtin` has its settings key and readable order. All are matched in **loudness**
(`TARGET_LOUDNESS`, ITU-R BS.1770 momentary loudness with 100 ms windows every 10 ms, the K filter
at 48 kHz) and none exceeds `PEAK` (−6 dBFS); the notices' volume applies after. They start and end
at zero with a few-millisecond ramp (no clicks). `cue_samples` gives the UI sounds
(`coroom_ui::sound::Cue`): the same family, very short and quiet (hover the quietest). `to_i16` and
`wav_pcm16` convert. Tests: short, unclipped, no DC, no clicks; equally loud within half a LU; each
distinct (spectrogram cosine < 0.8); with `COROOM_TONES_DIR` each is written as `<key>.wav`.

## UI sounds (`ui::ui_sound`)

- No waiting in the UI: a component's cue only reads atomics and queues the already synthesized
  sound (cached; hover at 8 rounded pitches); a thread plays it on the chosen output.
- One output open while in use: opening it per click would be late. The thread opens it with the
  first sound, mixes overlapping ones and closes it after `IDLE_CLOSE` (2 s) of silence.
- Silent when off in Notifications, at zero volume, with keyboard and mouse taken or the video full
  screen (`set_muted`); hover sounds at most once per `HOVER_GAP` (50 ms). `preview` plays a cue
  regardless (the Notifications preview). Like notices, it never reaches the room.
- `install` (once, at window start; repeated calls keep the same player) starts the thread and
  registers the player with `coroom_ui::sound`, silent until `configure(gain, device)` sets the
  volume and output from the settings.

## public entry points and their tests

| Item | What it does | Test |
|---|---|---|
| `Playback`, `playback` | what to play for a notice (`Source`, built-in fallback, gain, output); `None` when off or silent | `ui::sound::tests::playback_follows_the_settings` |
| `Wav`, `decode_wav` | a decoded WAV (rate, channels, interleaved `f32`); error in words for non-WAV or unsupported encodings | `ui::sound::tests::wavs_of_every_common_format_are_read` |
| `Wav::to_stereo_48k` | stereo 48 kHz, at most `max` long with a fade at the cut | `ui::sound::tests::custom_tones_are_resampled_and_capped` |
| `checked` | the picker's result with its error put in words and the chosen file validated (`check_tone`) | `ui::sound::tests::picked_files_are_checked_in_the_picker_task` |
| `pick_tone` | the system picker itself (blocking; `Ok(None)` when cancelled; an error without a picker) | none: it opens an interactive dialog; its result goes through `checked` |
| `RATE`, `MAX_SECONDS` | 48000 Hz synthesis rate; 0.6 s longest built-in tone | `ui::tones::tests::every_tone_is_short_soft_and_clean` |
| `Builtin::from_key` | the tone of a settings key, `None` for unknown keys | `ui::tones::tests::keys_round_trip` |
| `max_momentary_loudness` | highest BS.1770 momentary loudness in LUFS (−∞ for silence) | `ui::tones::tests::tones_are_equally_loud` |
| `install`, `configure` | the UI sound player and its volume and output | `ui::ui_sound::tests::configuring_reaches_the_installed_player` |

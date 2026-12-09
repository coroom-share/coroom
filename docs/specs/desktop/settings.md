# coroom desktop: saved settings (`ui::settings`)

## overview

The application settings, saved in `COROOM_DATA_DIR/settings.toml` (by default the user's data
directory: `crate::remote::default_data_dir`). Items carry no doc comments: documentation lives in
this spec (the screen that edits them is `ui::screens::settings`, in `settings-screen.md`).

The file is readable, tolerant TOML: what is missing takes its default and what is not understood is
ignored (with a notice), so a newer version or a hand edit never leaves the app unable to start. It
is written whole to a temporary file and renamed (never left half-written). It holds no secrets:
credentials go to the keyring (`crate::account`).

## appearance

- `FILE_NAME` (`settings.toml`): the file name inside the data directory.
- Accent names on screen come from the catalogs (`settings-accent-*`, `accent_name`), on each swatch's
  tooltip and in the hint; `system_accent` is the hint of the System chip.
- `ThemeChoice::{System, Light, Dark}`: the requested theme (System: the `Settings` portal or the
  Windows registry).
- `MotionChoice::{System, Reduced, Full}`: the requested motion: what the system asks (reduced
  motion and duration factor); reduced (short fades, no slides, scales or staggering); full, even if
  the system asks for less. `apply(system)`: the effective motion with what the system asks. The
  system duration factor is honoured in all three cases, except with Full when the system removes
  motion altogether (factor 0): then they run with their own durations.
- `Appearance { theme, accent, motion }`: light, dark or the system's; the accent, `"system"` or a key
  of `coroom_ui::theme::Accent::key`; motion.

## video

- `CodecChoice::{Auto, Av1, Hevc, H264}`: the preferred codec (Auto: the best one shared with the
  guests).
- `EncoderChoice`: the host encoder: Auto (the first that works, in this platform's order of
  preference), NVIDIA NVENC, AMD AMF, Intel Quick Sync, Vulkan Video, VA-API (Linux), software.
  `backend()`: the requested backend (`None`: automatic).
- `DecoderChoice::{Auto, Software}`: the guest decoder: GPU when possible, or software (more CPU; to
  rule out driver faults).
- `Resolution`: the maximum shared resolution (1280 × 720, 1920 × 1080, 2560 × 1440, 3840 × 2160);
  `ALL` from smallest to largest; `size()`: width and height.
- `QualityPreset`: the quality chosen when opening the room: three closed profiles (1080p at 60 fps
  capped at 10 Mbit/s; native resolution up to 4K at 60 fps capped at 20 Mbit/s; native up to 4K at
  120 fps uncapped with 4:4:4) and "Custom" when something in Advanced is touched (`Video::preset`).
  `PRESETS`: the three closed profiles in order. `apply(video)`: applies the profile to the video
  options (`Custom` touches nothing). `matching(video)`: the profile that matches these options
  (`Custom` when none does).
- `When::{Live, NextRoom}`: when a room setting takes effect: live, with the room open (tag "Live"), or
  when the room opens (tag "When the room opens").
- `VideoOption::{Resolution, Fps, Codec, Chroma444, Hdr}`: each Advanced video option, to know when it
  applies (`Video::when`).
- `Video`: the preferred codec; fps (30, 60 or 120); maximum resolution; 4:4:4 chroma (sharp text)
  when the encoder and the guests support it, and as guest accept it; HDR10 when capture, encoder and
  guests support it, and as guest accept it and switch the window to HDR when the screen exposes it;
  encoder (advanced); decoder as guest (advanced); the quality profile chosen in Share; as guest, sync
  presentation with the screen refresh (no tearing, up to one extra refresh of latency; off: the
  lowest-latency presentation). `when(option)`: codec, maximum resolution and fps change with the
  room open (the encoder reopens with an intra frame); 4:4:4 and HDR when the next room opens (they
  change how capture is requested, on GPU or CPU, which is only decided when it starts).
- `FPS_CHOICES` (30, 60, 120): accepted fps values.

## room and sounds

- `Room`: chat and notices inside the room: guests join with the microphone closed (voice permission
  is given later); the settings of before `Notifications` (whether the chat sounded, and its tone
  file), only read to move them to `Notifications::chat_message` (`Settings::sanitized`), never written
  again; desktop notification with the window unfocused; a 5 s bubble over the video with the panel
  closed; as guest, who is speaking at the top left of the video.
- `SoundEvent`: each notice with a sound: someone joins the room (everyone in it; not oneself on
  joining); someone leaves, or the host closes it (everyone in it); a new chat message with the chat
  closed or the window unfocused; someone asks to join your room (host only); you are invited to a
  room, or the host offers you theirs; you are let into the room you asked to join; you were handed the
  room (you are now the host); someone asks for your friendship. `ALL`: all, in Settings order.
  `default_tone()`: the built-in tone that plays unless another is chosen. `priority()`: the priority
  when notices come together (`ui::notify`): one does not play if another of its priority or higher
  played in the last second; what asks for an answer, highest.
- `SoundChoice::{Off, File, Tone(Builtin)}`: what plays in a notice: nothing, an own file or one of
  coroom's tones. In `settings.toml`: `"off"`, `"file"` or the tone key (`"rise"`).
- `EventSound { tone, file }`: a notice's sound: what plays, and the own file (remembered even when
  another tone is chosen, to go back to it; on Windows WAV only). `tone(tone)`: a built-in tone
  without a file. `is_on()`: whether something plays.

## notifications

- `DEFAULT_NOTIFICATION_VOLUME` (80 %). `DEFAULT_INTERFACE_VOLUME` (50 %, −12 dB: below the notices).
- `Notifications`: the notices volume in percent (0–100), apart from the room's; the sound of each
  notice (someone joins, leaves, chat message, someone asks to join (host), you are invited, you are
  let in, you are now the host, friend request); interface sounds (on press, opening panels,
  confirming), apart from the notices, on by default; their volume (0–100). `sound(event)`,
  `sound_mut(event)`. `gain()`: the linear gain of the volume, the square of the percentage, which
  sounds more even along the slider than a straight line (80 % ≈ −4 dB, 50 % ≈ −12 dB).
  `interface_gain()`: the same for interface sounds; zero when they are off.
- `NotificationsFile`, `EventSoundFile`: `Notifications` and `EventSound` as they come in
  `settings.toml`, trusting nothing: a value that is not understood (a tone that does not exist, from
  another version or a hand edit; a notice without `tone`; a volume that is not a number) leaves that
  notice's default, and the rest of the settings stay as they were. `into_sound(event)`: the sound of
  `event`, what is understood of it and its default tone otherwise.

## audio

- `VoiceMode::{Activity, PushToTalk}`: opens when speaking, or push to talk.
- `Audio`: speak into the room with the microphone; microphone and output by name (`None`: the
  system's); voice activation or push to talk; the push-to-talk key (names of
  `coroom_session::input::keymap`); the noise suppression quality, always on (`NoiseQuality::{Basic, Standard, Advanced}`, Standard by
  default; `NoiseQuality::ALL` in that order; `processing()`: the same quality for
  `coroom_audio::processing`); applications always removed
  from the audio when sharing the screen (`RememberedApp { key, name }`: key of
  `coroom_session::audio::apps::PlayingApp::key` and display name); as host, share the microphone with
  the room (applied when it opens; `voice` is the same as guest); each participant's voice volume on
  this computer by account name, in percent (0–200), only those other than 100, applied when that
  person appears in the room, sharing or as guest; participants whose voice is not heard on this
  computer, by account name, muted again when they appear in the room, also on reconnecting or moving
  to another room; the game audio volume as guest (0–200, 100 normal), apart from each voice and from
  muting it, applied on joining a room; the own voice volume sent (how loud the others hear you,
  0–200, 100 normal), sharing or as guest.
- `DEFAULT_VOICE_VOLUME` (100). `MAX_VOICE_VOLUME` (200: double,
  `coroom_session::remote::audio::MAX_VOICE_GAIN`). `voice_gain(percent)`: the linear gain of a
  percentage.
- `voice_volume(name)`: the remembered volume of `name`'s voice (`DEFAULT_VOICE_VOLUME` when untouched).
  `set_voice_volume(name, percent)`: remembers it; normal is forgotten (it takes no space).
  `voice_muted(name)`, `set_voice_muted(name, muted)`: whether `name`'s voice is not heard on this
  computer, and remembering (or forgetting) it.

## shortcuts, input, network, updates and servers

- `Shortcuts`: the guest shortcuts (always with `Ctrl+Alt`), one letter each: immersive / desktop;
  release keyboard and mouse (until the next click on the video); connection panel (statistics); room
  chat; leave the room; mute the microphone; mute the game; controllers panel; turn the video off and
  on. `letters()`: the nine letters in order (that of `letter_mut`). `letter_mut(index)`: the letter of
  shortcut `index` of `letters` (past the last, the last). `is_valid()`: no repeated letters and all
  ASCII letters. `free_new()`: settings from before a new shortcut (release keyboard and mouse, turn
  the video off): if its default letter is already used by another chosen shortcut it takes the first
  free one instead of losing the others.
- `Input`: the editable shortcuts; the controller slot offered first when giving a controller to a
  guest (`0`: the first free); which controller this computer sends as guest.
- `Network`: always use the server relay; the local UDP port (`0`: any); ask the router to open the UDP
  port (UPnP, NAT-PMP or PCP) for the direct connection.
- `Updates` (`crate::update`): check for a new version in the project releases; every how many hours
  (24 or 168); the last check, in seconds since 1970; download and install the new version by itself
  (when this package can); off, it only notifies.
- `ServerEntry { url, fingerprint, tcp_port, username }`: a known server: URL (`https://host[:port]`),
  the fingerprint of the trusted self-signed certificate if any, the TCP fallback port when it is not
  the URL's, and the last username used.
- `KnownPeer`: a peer seen in a room: display name, identity fingerprint and the safety number between
  both, to compare later.

## the whole

- `Settings`: appearance, video, audio and voice, input, network, room chat and notices, notices with
  sound, new-version notice, known servers (the first is the last used) and peers seen in rooms.
- `sanitized()`: fixes out-of-range values (for example from a hand edit). When the saved profile and
  the options disagree (settings from another version), the options decide. `migrate_chat_sound()`:
  moves the old chat sound (`[room] chat_sound` and `chat_sound_file`) to
  `Notifications::chat_message`: off stays off, an own file keeps playing and, otherwise, the usual
  bell.
- `load(path)`: reads the settings from `path`; when missing, the defaults; when damaged or unreadable, the
  defaults and a short sentence for the notice (to warn without failing to
  start); the parser or system message and the file path go to the log, never to the screen. `save(path)`: saves to `path` (through a
  temporary file that is renamed).
- `remember_server(server)`: remembers `server` as the last used. `forget_server(url)`.
  `remember_peer(peer)`: remembers a peer's safety number (replacing the previous one of that peer).
- `temporary_path(path)`: the temporary file written before renaming to `path`, beside it and
  belonging to this process: two coroom instances with the same data directory do not overwrite each
  other's temporary file (within the process, saves already go one at a time).
- `data_dir()`: `COROOM_DATA_DIR` when set, otherwise the user's. `explicit_data_dir()`: the data
  directory when one was asked with `COROOM_DATA_DIR`: then the identity and credentials also go to
  files in that directory (a separate profile, without the keyring), as with `--data-dir` on the
  command line. `path_in(data_dir)`: the settings path in `data_dir`.

## files

All under `apps/desktop/src/ui/settings/`. `mod.rs` holds the shared imports and re-exports; child
modules use `super::*`.

| File | Responsibility |
|---|---|
| `appearance.rs` | `FILE_NAME`, `ThemeChoice`, `MotionChoice`, `Appearance` |
| `codecs.rs` | `CodecChoice`, `EncoderChoice`, `DecoderChoice`, `Resolution` |
| `video.rs` | `QualityPreset`, `When`, `VideoOption`, `Video` |
| `room.rs` | `Room` |
| `sounds.rs` | `SoundEvent`, `SoundChoice`, `EventSound` |
| `notifications.rs` | `Notifications` and its tolerant file form |
| `audio.rs` | `VoiceMode`, `Audio`, voice volumes, `RememberedApp` |
| `shortcuts.rs` | `Shortcuts` |
| `network.rs` | `Input`, `Network`, `Updates`, `ServerEntry`, `KnownPeer` |
| `model.rs` | `Settings`, `FPS_CHOICES`, loading, saving and sanitizing |
| `paths.rs` | `temporary_path`, `data_dir`, `explicit_data_dir`, `path_in` |
| `tests.rs`, `tests/*.rs` | Unit tests |

## tests

All unit tests: `settings/tests/files.rs` (round trip through TOML; the motion choice defaults to the
system and combines with it; the save temporary is unique per process and cleaned up; partial and
broken files fall back to defaults), `tests/audio.rs` (voice volumes remember only what differs from
normal; local mutes are remembered by name; the game volume is normal by default and bounded; quality
presets apply and are recognised), `tests/shortcuts.rs` (shortcuts must be distinct letters; the
release and video shortcuts take a free letter in old settings; servers keep the last one first),
`tests/notifications.rs` (the old chat sound moves to notifications; a bad notification value keeps
the other settings; notification settings are sanitized).

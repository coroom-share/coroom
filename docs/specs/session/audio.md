# coroom-session: remote::audio, remote::audio::error, remote::audio::config, remote::audio::slots, remote::audio::control, remote::audio::switch

## remote::audio

Game audio and room voice in the remote session.

**Sending** (threads `audio-cap` and `voice-cap`): source → (voice only: processing and VAD or
push-to-talk) → Opus → `AudioHeader` + packet → **SFrame** with the sender's key and the track as
metadata → one datagram per target (`coroom_transport::media::audio_datagram`). `capture_us` is
in the **host clock**: the host's own (the common origin of all its `MediaSender`s) or, on the
guest, its local time converted with the `Ping`/`Pong` offset.

**Receiving** (thread `audio-net`, its own real-time thread outside the network runtime):
`read_audio_datagram_blocking` → SFrame (tells sender and track) → audio header → channel to
`audio-play`. On the host, the voice of a guest with voice permission is **forwarded as is** (the
same encrypted datagram, never decrypted-and-re-encrypted) to the other permitted guests; the
host decrypts it only to hear it and to verify who sent it.

**Playback** (thread `audio-play`): one `JitterBuffer` and one `OpusDecoder` per sender and track
(PLC, in-band FEC or DRED on losses), mix (`Mixer`, game mutable) and the sink, which sets the
pace. On the guest, `AvSync` compares each game frame with the nearest captured video frame and
adjusts the game buffer every `RECOMMEND_PERIOD` (100 ms), never delaying audio beyond
`coroom_audio::sync::DEFAULT_MAX_DELAY`. Every frame leaves its marks in the `LatencyLedger`
(`AudioStage`); counters are published every half second.

**No hot-path allocations**: PCM, Opus, SFrame and packet buffers are reserved at start (packets
travel through the channel by value, payload in an array). The only per-frame allocation is the
datagram `Bytes` handed to `quinn` (shared by all targets). Playback, which in pull mode runs on
the device's real-time thread, neither allocates nor takes locks: ledger marks, counters, sync
percentiles, new senders (prepared in advance) and retired senders go through bounded channels to
a housekeeping thread (`audio-play` itself in pull mode, `audio-stats` with the sink queue); voice
mutes and volumes are atomic slots (`ControlInner::muted_voices`, `ControlInner::voice_gains`),
the game volume an atomic (`ControlInner::game_gain`); the session clock lock is taken only once
every `SYNC_TICKS` frames to renew the anchor used to convert capture marks
(`Playout::local_capture`). The only sort is the copy of 200 jitter transits inside the jitter
buffer's own memory.

Constants:

| name | value | meaning |
|---|---|---|
| `MAX_PACKET` (pub) | `coroom_audio::jitter::MAX_PACKET` | max Opus packet bytes on the wire |
| `MAX_VOICE_GAIN` (pub) | 2.0 | max linear gain of a voice, of the game and of the own mic (2 = double; the mixer limiter prevents clipping) |
| `DEFAULT_GAME_BITRATE` (pub) | 128 000 bit/s | game default |
| `DEFAULT_VOICE_BITRATE` (pub) | 32 000 bit/s | voice default |
| `PACKET_QUEUE` | 512 | packets in flight between network and playback |
| `PUBLISH_TICKS` | 50 | playback frames between counter publications (0.5 s) |
| `SYNC_TICKS` | `RECOMMEND_PERIOD / FRAME_DURATION` (10) | frames between A/V sync adjustments (100 ms); `PUBLISH_TICKS` must be a multiple (compile-time assert) so the snapshot falls on a sync frame |
| `IDLE_SOURCE` | 60 s | a sender silent this long is forgotten (buffer and decoder) |
| `PULL_WATCH` | 20 ms | how often `audio-play` checks a pull device / housekeeping period |
| `MAX_VOICES` | 16 | concurrent voice senders |
| `GAME_SOURCE` | `u32::MAX` | mixer source id of the game |
| `DEAD_DEVICE_POLL` | 20 ms | with no working device, how often to check whether another was chosen |

Items:
- `report(core, issue)`: emits `SessionEvent::Audio(issue)`.
- `realtime(thread)`: promotes the calling audio thread to real time (`coroom_audio::realtime`);
  if refused, continues at normal priority (logged at debug).
- `Packet` (crate): received packet on its way to playback, by value (no allocation): `track`,
  `source` (SFrame leaf on the guest, guest id on the host), `header`, `arrived`, `redundant`
  (a copy of an earlier packet), `len`, `data`.
  `Packet::parse_all(track, source, plain, arrived)` builds the packet from the plaintext (header,
  copies, Opus) and one `redundant` packet per copy (`seq − i`, `capture_us` and `arrived` moved
  back by `i` packets, without the `REDUNDANT` flag); nothing if the header or the copies are
  invalid or the Opus payload is empty or longer than `MAX_PACKET`, and no copy without the packet.
  `Packet::parse` gives only the packet.
- `packet_channel()`: bounded (`PACKET_QUEUE`) channel to `audio-play`.
- `extend_us(reference, low)`: extends the low 32 bits of a µs timestamp to a full value near
  `reference` (the current time in that clock); handles wrap-around and slightly-future values;
  never negative.
- `AudioOut` (crate trait): where emitted audio goes. `send(track, seq, sealed) -> bool` (sent to
  any target), `has_targets(track)` (if not, nothing is encoded), `host_us(at)` (`at` in host-clock
  µs if known yet), `speaking(bool)` (tells the others via `VoiceState`), `loss()` (highest loss
  measured on the paths to the receivers, 0..1; `None` by default and while nothing is measured;
  the host gives the highest `MediaSender::path_loss` of its links).

## remote::audio::error

- `DeviceSwitchError` (pub): why a device could not be switched with the room open
  (`AudioControl::replace_mic`, `replace_speaker`); the UI explains it with its own texts.
  - `NotRunning`: the session does not run that device (joined without mic/output, or ended);
    the choice applies to the next session.
  - `Open(AudioError)`: the new device could not be opened; the previous one stays.
  - `Incompatible`: the new output works differently (pull vs. queue) from the current one.
  - `Timeout`: the audio thread did not answer in time.
  - Display: "the room does not use that device", "could not open: {err}", "the new output works
    differently", "the room audio did not answer in time".
- `AudioIssue` (pub): a room device that does not work; the session continues (without voice or
  without hearing) until another is chosen (`SessionEvent::Audio`). Reported once per failure.
  `MicUnavailable` (could not open on join), `MicLost` (stopped working: unplugged, invalidated by
  the system…), `SpeakerUnavailable`, `SpeakerLost`. Display: "no microphone: {err}", "the
  microphone stopped: {err}", "no audio output: {err}", "the audio output stopped: {err}".

## remote::audio::config

- `TalkMode` (pub): `VoiceActivity` (VAD with hysteresis, default) or `PushToTalk` (`--ptt KEY`:
  only while the key is held).
- `VoiceInput` (pub): `mic`, `processing` (NS, AGC, AEC), `talk`, `bitrate` (32–48 kbit/s).
  `VoiceInput::new(mic)`: full processing, voice activity, `DEFAULT_VOICE_BITRATE`.
- `HostAudio` (pub, `RemoteSession::with_host_audio`): `game` (source of game audio; `None` = no
  game audio), `game_bitrate` (128–160 kbit/s), `frame_ms` (10 ms default, 20 ms if the packet rate
  is tight), `voice` (`None` = the host does not talk), `speaker` (where guests' voices play;
  `None` = not heard, still forwarded).
- `GuestAudio` (pub, `RemoteSession::with_guest_audio`): `speaker` (game + voices output, stereo;
  `None` = nothing heard), `voice` (`--voice`; sent only with host permission), `mute_game`
  (start with game muted, `--mute-game`), `frame_ms` (voice packet duration, 10 or 20 ms).

## remote::audio::slots

Shared state behind `AudioControl`.
- `ControlInner`: atomics `mic_muted`, `game_muted`, `push_to_talk`, `talk_pressed`,
  `voice_allowed`, `voice_enabled`, `speaking`; `talkers` (mutex set); plus:
  - `muted_voices: [AtomicU64; MUTED_SLOTS]`: voices this machine does not want to hear, by sender
    (SFrame leaf on the guest, guest id on the host). Only affects local playback. Atomic slots
    (`MUTED_USED | sender`, or 0 when free) instead of a locked set because playback checks them
    per voice and frame from the device thread.
  - `voice_gains: [AtomicU64; GAIN_SLOTS]`: per-sender volume when not normal (1.0): slot =
    `GAIN_USED | gain bits << 32 | sender`, 0 when free. A voice without a slot plays at 1.0.
  - `game_gain`: game volume here, independent of `game_muted` (which wins).
  - `mic_gain`: volume of the own voice sent (how loud others hear it), independent of mic mute.
  - `new_mic: Pending<MicSwap>`: new mic chosen while running, **already open**, adopted by
    `voice-cap`, which returns the old one through the channel so it is released outside real time.
  - `new_speaker: Pending<SpeakerSwap>`: new output adopted by playback, which answers whether it
    opened.
  - `new_noise: Pending<NoiseStage>`: a noise suppression quality already loaded, adopted by
    `voice-cap` before its next frame (`VoiceProcessor::set_noise`).
  - `speaker_format`: format of the output in use (to open an identical one) while playback runs.
  - `mic_running`: the `voice-cap` thread runs (even if its mic does not work).
  - `switching`: one device switch at a time.
- `MUTED_SLOTS = 2 * MAX_VOICES`, `MUTED_USED = 1 << 32` (occupied mark; sender in low 32 bits).
- `GAIN_SLOTS = 2 * MAX_VOICES`, `GAIN_USED = 1 << 63`: the sign bit of the gain (never negative)
  in the high 32 bits, where the `f32` bits go; sender in the low 32 bits.
- `MicSwap = (Box<dyn AudioSource>, Sender<Box<dyn AudioSource>>)`; `SpeakerSwap = (Box<dyn
  AudioSink>, Sender<Result<(), DeviceSwitchError>>)`.
- `RunningFlag`: marks an audio thread as running while alive and clears it on drop (any exit).
- `Pending<T>`: a device requested while running, adopted by the thread that uses it; the flag is
  an atomic so that thread can check it every frame without taking the lock. `put`, `take`,
  `waiting` (whether a value is still there, without taking it).
- `Gain`: `f32` bits in an `AtomicU32`, so playback/capture read it lock-free each frame; 1.0
  initially. `set` clamps via `clamp_gain`.
- `clamp_gain(g)`: clamp to `0.0..=MAX_VOICE_GAIN`; non-finite → 1.0.
- `gain_key`, `gain_slot_is`, `gain_of`: encode a gain slot, test whether a slot belongs to a
  sender, read its gain.

## remote::audio::control

- `AudioControl` (pub, `Clone`, `Default`): audio controls touched live by the window and the
  console (shortcuts `Ctrl+Alt+M`, `Ctrl+Alt+V`, push-to-talk key) and state shown by the overlay.
  - `toggle_mic() -> bool` (returns whether now muted), `set_mic_muted`, `mic_muted`.
  - `toggle_game() -> bool`, `set_game_muted`, `game_muted`.
  - `set_game_gain(g)` / `game_gain()`: local game volume, linear 0.0–`MAX_VOICE_GAIN` (clamped;
    non-finite = 1.0). Independent of mute, which wins: muted plays nothing whatever the gain and
    keeps the gain for later. Lock-free read (mixer, device thread, per frame).
  - `set_mic_gain(g)` / `mic_gain()`: volume of the own voice sent, same range rules; applied
    after processing so AGC does not undo it. Independent of mic mute.
  - `set_talk_pressed`, `push_to_talk`, `set_push_to_talk` (crate).
  - `voice_allowed` (host always; guest if permitted), `set_voice_allowed` (crate).
  - `voice_enabled` (this end has a mic in the session), `set_voice_enabled` (crate).
  - `speaking` (voice is being sent now), `set_speaking` (crate; returns whether it changed).
  - `set_voice_muted(source, muted)` / `voice_muted(source)`: stop/resume hearing `source` (SFrame
    leaf of a member on the guest, `RoomMember::leaf`, or guest id on the host). Local only; one
    slot per sender; if all slots are full the mute is not applied (debug log); lock-free read.
  - `set_voice_gain(source, g)` / `voice_gain(source)`: local per-voice volume; 1.0 frees the
    slot; same range rules; a muted voice keeps its volume; if no slot is free the voice stays at
    1.0 (debug log); lock-free read.
  - `talkers()`: who is talking (guest ids; 0 = host), from `VoiceState`; `set_talker` (crate).
  - `status_label()`: local state in words: "no microphone", "no voice permission", "microphone
    muted", "push to talk", "talking (push to talk)", "talking (voice activity)", "microphone open
    (voice activity)", followed by " · game muted" when the game is muted.
- `talker_label(who)` (pub): "host" for 0, otherwise "guest N".

## remote::audio::switch

Device switching on `AudioControl` (one at a time, `switching` lock).
- `set_noise_quality(quality)`: changes the noise suppression of the running voice. Loads the
  model on the calling thread (never on `voice-cap`, which keeps the old one meanwhile) and leaves
  it in `new_noise`; a later call replaces one not yet picked up. Load errors are returned and the
  voice keeps its quality. Without voice in the session nothing picks it up and nothing changes.
- `replace_mic(mic)`: switch microphone without reconnecting. Blocks (up to seconds): opens `mic`
  on the calling thread, never on the real-time voice thread, which keeps using the old one
  meanwhile; `voice-cap` adopts it before its next frame (also if the old one failed) and the old
  one is released here. If `mic` does not open, the old one stays and the error is returned. No
  voice in the session (joined without mic, or ended): `NotRunning`. If nobody picks the new mic up
  within `SWITCH_PICKUP` (or the thread ends), it is stopped here and `Timeout`/`NotRunning`
  returned; if it was already picked up, the old one is about to arrive.
- `replace_speaker(speaker)`: switch output without reconnecting. Blocks until playback releases
  the old one and opens `speaker` (also if the old one failed) and returns whether it opened; on
  failure playback returns to the old one. `speaker` must accept `speaker_format`. No playback:
  `NotRunning`. Not picked up within `SWITCH_PICKUP`: released here unopened, `Timeout` (or
  `NotRunning` if playback ended); no answer within `SWITCH_ANSWER`: `Timeout`.
- `speaker_format()`: output format in use, to open an identical one; `None` without playback in
  this session (there is playback even if its output does not work). `set_speaker_format` (module).
- Constants: `SWITCH_POLL` 50 ms (how often the requester checks the audio thread is still
  there), `SWITCH_PICKUP` 2 s (wait for the thread to pick the device up; it checks every frame),
  `SWITCH_ANSWER` 15 s (max wait for whether the new output opened: opening takes up to 5 s with
  WASAPI and, on failure, reopening the old one as long again).

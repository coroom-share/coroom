# coroom desktop: `remote`

## overview

`coroom host` and `coroom join`: the remote session from the command line. Items carry no doc
comments: documentation lives in this spec.

- **Identity**: kept in the system keyring; without a keyring, without a window (`--headless`) or
  with `--data-dir`, in `identity.p8` of the data directory (`default_data_dir`). The Linux keyring
  blocks (D-Bus), so it is read before the session starts, since the session creates its own
  `tokio` runtime. Inside Flatpak the identity is sealed with the `Secret` portal key
  ([`portal.md`](portal.md)). `load_identity` loads (or creates the first time) the identity and
  says where it is kept; a keyring that does not answer falls back to a file with a warning.
- **Server trust**: the system roots or, in development, the fingerprint of the self-signed
  certificate (`--trust-fingerprint`, the one `coroom-server` prints at start). Without the flag,
  the fingerprint saved at sign-in, if any.
- **Accounts**: `host` and `join` use the token saved by `coroom login` for that server (and its
  fingerprint); `--server` may be omitted (the last one used) and `--dev-token` only works with
  servers in development mode. `coroom host --invite NAME` and the console's `invite NAME` invite
  online friends; `coroom join` without a code waits for invitations and lists them
  (`wait_for_invitation`).
- **Input**: `coroom host` takes console commands (`ConsoleCommand`, `help` explains them) and
  `--auto-allow kbm,pad` grants permissions to each guest who joins; with `--source screen` capture
  and injection share **one portal session** (`RemoteDesktop` + `ScreenCast`).
  `coroom join --headless --input-script FILE` plays an input script (`play_script`).
- **Audio and voice**: `coroom host --audio none|system|app NAME|process PID --voice [--mic NAME]`
  and `coroom join [--mute-game] [--voice] [--ptt KEY] [--mic] [--speaker]` (`HostAudioOptions`,
  `JoinAudioOptions`). Without a window the devices are synthetic: tones instead of the game and the
  microphone, and outputs that make no sound (for the tests).
- **Chat**: `say TEXT` in the `coroom host` console and in the `coroom join --headless` one
  (`JoinCommand`), `clear-chat` in the host's; messages print as `[21:05] Name: text` in local time
  (`chat_line`). Pictures, in both consoles (`PictureCommand`): `image PATH [TEXT]` sends a file
  (a path with spaces goes in double quotes), `save-image ID PATH` writes a picture of the chat to
  a new file and `cancel-image ID` stops one whose message has not left. A message with a picture
  prints it as `[image PNG 1280x720 88 KB <id>]`, and each change of a picture as
  `Chat image <id>: <state>.`

## network (`net`)

`NetOptions`, shared by `host` and `join`: server URL (`None` = the last one signed in to),
development token (development servers only; otherwise the account token saved by `coroom login`),
SHA-256 fingerprint of a development server's self-signed certificate, forced relay, asking the
router to open the UDP port (UPnP, NAT-PMP or PCP) for the direct connection, data directory
(`None` = keyring or the user's), headless (identity to a file), a fixed local UDP port (Settings →
Network; `None` = the system's) and, in development only, media without SFrame.

- `default_data_dir`: `COROOM_DATA_DIR` if set; otherwise `$XDG_DATA_HOME/coroom`,
  `%APPDATA%\coroom` or `~/.local/share/coroom`, whichever the system defines first.
- `NetOptions::account`: the equivalent account options (server, fingerprint, data directory);
  `NetOptions::session`: the account session on the server (not in development mode).
- `remote_config`: the session configuration from the options: the development token if given,
  otherwise the account saved for the server (with its fingerprint). Pacing A/B experiments read
  `COROOM_PACING_SHARE`, `COROOM_KEYFRAME_PACING_INTERVALS`… without a rebuild.

## events (`events`)

- `print_events` prints the session events on a separate thread (to standard error if `stderr`);
  `print_events_forwarding` also forwards the id of each guest who joins (for `--auto-allow`).
- `chat_line`: a chat message as the console prints it, `[21:05] Bruno: text`, in local time.
  `describe_event`: the chat through `chat_line`, the rest with its `Display`.
- `describe_guest`: one `list` line per guest: path, RTT, permissions, gamepad (converted or as is,
  with VID:PID), input events applied and dropped and their p50/p95 latency, and a missing input
  key. A gamepad that could not be created prints the whole reason ("THEIR GAMEPAD DOES NOT WORK"),
  since the console otherwise only said the guest had a slot.

## console (`console`, `apply`, `host_console`, `join_console`)

- `AutoAllow` (`--auto-allow`): keyboard and mouse and/or the first free gamepad slot;
  `AutoAllow::parse` reads `kbm`, `pad` or `kbm,pad`; `is_empty` when it grants nothing.
- `Grant` (for `allow`): `KeyboardMouse`, `Pad(slot)`, `Raw` (the gamepad as is; otherwise
  converted to Xbox 360), `Voice`. `Revoke` (for `deny`): `KeyboardMouse`, `Pad`, `Raw` (the gamepad
  goes back to converted), `Voice`.
- `ConsoleCommand`: `Invite(name)`, `Help`, `List` (guests and permissions), `Allow`, `Deny`,
  `Pause` (everyone's input), `Resume`, `Kick`, `Say(text)`, `Picture(command)`, `ClearChat` (for
  everyone), `Quit` (close the room). `CONSOLE_HELP` lists them.
- `say_text`: the text of `say TEXT` (everything after the command, as is, spaces and emoji
  included) when the line is that command. `parse_console` reads a command; `Ok(None)` for an
  empty line; unknown commands and extra words are errors that name them.
- `free_slot`: the first free gamepad slot. `FriendResolver` resolves a friend's name to their
  server user (for `invite`); `invite_friend` invites `name` to the room of `session`.
- `apply_console` applies a command and returns what to print. A `say` prints when the session
  delivers it (`ChatMessage`), not before.
- `JoinCommand`: `Say(text)`, `Picture(command)`, `Help`, `Quit`; `JOIN_CONSOLE_HELP`.
  `parse_join_console`: an empty line is quit. `run_join_console`: `say` writes to the chat until
  `quit` (or an empty line), the end of the input or the end of the session; without a console (in
  the background) it runs until the session ends.
- `PictureCommand`: `Send { path, text }`, `Save { id, path }`, `Cancel(id)`. `picture_command`
  reads one (`Ok(None)` when the line is another command); the identifier is the 32 hexadecimal
  digits of the chat line. `apply_picture` applies it and returns what to print: `Send` reads and
  prepares the file (`clip::load`) and queues it; `Save` writes the picture as it travelled and
  never over an existing file; when the picture has not arrived it asks for it (or says it is on
  its way) and to repeat the command, and for an own one that was not sent, to send the file
  again; `Cancel` stops an upload and says so, or says why not (unknown, its message already left,
  or it is in the chat, as every picture of the host is from the start).
- `auto_allow_guest`: `--auto-allow` grants `guest` what was asked (the first free slot for `pad`).
  `stdin_lines` reads standard input on a blocking thread (it ends when the input closes).
- `run_host_console`: handles commands and `--auto-allow` until `quit`, until the session ends or,
  with `--frames`, until they are sent. Without a console it runs until the session ends.

## audio (`audio`, `join`)

- Synthetic tones without a window: `SYNTHETIC_GAME_HZ` (game), `SYNTHETIC_HOST_VOICE_HZ` and
  `SYNTHETIC_GUEST_VOICE_HZ` (microphones). `synthetic_voice` is a tone without processing (noise
  suppression attenuates steady tones).
- `HostAudioOptions`: game capture (`--audio`), host voice (`--voice`), microphone (`--mic`) and
  output for the guests' voices (`--speaker`) by name, packet length (10 or 20 ms,
  `--audio-frame-ms`) and the noise suppression quality (Settings → Audio; Standard from the
  command line).
- `parse_game_capture` reads `--audio none|system|apps-except A,B|apps-only A,B|app NAME|process
  PID`.
- `idle_room_game_capture`: the game audio of a room that opens without sharing (voice only, or the
  one opened when accepting another host's). The capture opens at once, though the session sends
  nothing from it until something is shared, so that "Share screen or window" brings the audio
  immediately (with the chosen application filter). All applications except `excluded` when this
  computer splits audio per application (PipeWire, or WASAPI with per-process loopback); otherwise
  what plays on the system output (WASAPI loopback; on Linux `System` is the same per-application
  mix and fails in the same case).
- `host_audio` / `guest_audio`: the platform's audio or the synthetic one (without a window); a
  missing device is a warning and the session goes on without it.
- `JoinAudioOptions`: no audio at all, start with the game muted (`--mute-game`), own voice
  (`--voice`), push-to-talk key (`--ptt KEY`; without it, voice activation), microphone and output
  by name, and the noise suppression quality.

## host (`host`)

`HostOptions`: network, video source (with `Source::Screen`, screen or application and the target
if the UI picked it), the saved remote control token (`input_token`), video (`frames` stops after sending that many), forced codec and encoder
backend (`None`: negotiated / the best that works), permissions for each guest who joins, guests
joining muted (no voice until given), gamepads as keys on Windows instead of the virtual gamepad
driver, game audio and voice, and friends to invite as soon as the room exists (`--invite`).

- `host_encoders`: the host encoders for the options (the ones that passed the probe); the
  calibration of "auto" (which backend is fastest on this GPU) is remembered across starts.
- `start_host`: prepares and starts the host session. With the screen, capture and keyboard and
  mouse injection share one portal session (one dialog and one token on Linux); the console saves
  the portal's token in the data directory so it does not ask next time.
- `prepare_host`: prepares without starting: encoders, capture (on Linux the portal dialog when
  there is no token; `on_token` receives the one the portal gives, see
  `coroom_session::capture::RestoreTokenSink`), input and audio. `start_prepared_host` connects to
  the server and creates the room.
- `share_source`: capture of the choice (when the room opens or when the source changes with it
  open) and, on Linux, the EIS connection of its portal session for keyboard and mouse, opened with
  the saved remote control token so the portal does not ask again
  (`capture::share_capturer_with_input`).

## guest (`join`, `invitation`, `headless`)

`JoinOptions`: network, room code (empty: wait for an invitation), `first` (without a code, take the
first invitation without asking), frames to present (`None` = until closed), forced decoder
backend, input script (`--input-script`, headless only), audio and voice, and accepting 4:4:4 and
HDR10 when the host sends them and this computer decodes them.

- `wait_for_invitation`: `coroom join` without a code opens the signaling with the account, lists
  the invitations that arrive from friends and returns the chosen code (with `first`, the first).
- `start_guest`: prepares and starts the guest session presenting into `sink`, the decoded image
  where `output` says. Errors are `JoinError`: `Refused(JoinFailure)` when the server or the link
  says why the room cannot be joined (no room, full, server silent, identity changed), shown under
  the code field; `Other(text)` for the rest. "Software" is applied in the session (it can be undone while running);
  another specific backend (`--decoder`) here.
- `finish_session` closes the session and returns its summary, or why it ended with an error.
  `Ended { summary, error }`: the latency summary (`None` if there was never a session) and the
  reason when it ended by an error (the host closed the room, the link dropped); both are printed,
  the summary first. A session that never reached the room (unknown code, absent host) has no
  summary: it would be a table of zeros. `Ended::failed(error)`: no summary, only the error (test
  `remote::tests::a_session_that_never_reached_the_room_has_no_summary`).
- `SCRIPT_READY_TIMEOUT` (20 s): the most it waits for the input channel before playing a script.
  `play_script` plays it as soon as the channel is open.
- `run_join_headless`: null presentation until `frames` are presented (or the session or the input
  script ends) and a final summary. Without a window the GPU decoders' image stays on the GPU; the
  end of a script waits a moment so its last events arrive.

## tests

Unit tests (`remote/tests.rs`, `tests/more.rs`) cover the console parser, `say` with its spaces and
emoji, the help texts, the configuration (a saved session is required without a development token)
and `Ended` (an unknown room ends with the error and no table; a session that ends well keeps its
summary even when empty). The end-to-end scenarios are in [`remote-tests.md`](remote-tests.md).

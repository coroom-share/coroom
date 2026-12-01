# coroom desktop: `portal`

## overview

Desktop portals outside capture: the `Secret` portal inside Flatpak and the remembered permission
of the `ScreenCast` portal. Items carry no doc comments: documentation lives in this spec.

**Secret.** In the sandbox the system keyring is not visible without
`--talk-name=org.freedesktop.secrets` (which would open all the user's secrets). The `Secret` portal
gives the app its own secret, kept by the desktop's keyring; the key that seals the identity and
the credentials in the data directory comes from it (`coroom_transport::crypto::sealed`). Outside
Flatpak it is not used: the usual keyring is there.

- `in_flatpak`: whether the app runs inside Flatpak.
- `seal_key`: the `Secret` portal's sealing key when running in Flatpak and the portal answers
  (asked once per process); `None` outside Flatpak or when the portal fails (then the keyring or a
  file is used, as usual). The request runs on its own thread, since the caller may be inside a
  `tokio` runtime, and waits at most `SECRET_TIMEOUT` (5 s): without a backend serving it (KDE
  Plasma without gnome-keyring) the request never ends.

**ScreenCast.** The portal remembers what the user chose in its dialog if it is given back the
restore token it issued; without it, it asks on every start. `RestoreTokens` keeps those tokens in
`portal.json` (`RESTORE_TOKENS_FILE`, apart from the user's `settings.toml`) in the data directory,
one per source kind (the portal gives different tokens for a monitor and a window), with
permissions 0600: whoever has the token shares the screen without the system asking, so it is as
sensitive as a credential. The app and the console (`coroom host`, `coroom probe`) go through here,
and the capture backend reports each new token (the portal renews it on every start) and the ones
no longer valid (`coroom_session::capture::RestoreTokenSink`).

- `REMEMBERS_SHARE_PERMISSION`: whether this system remembers the share permission across runs: on
  Linux through the portal; on Windows capture does not ask.
- `RestoreTokens { screen, window, input }`: `input` is the remote control permission saved by
  "Allow" in Help and diagnostics (`input()`, `set_input(token)`); `load(path)` (no file, or one that cannot be understood,
  logged, means no tokens: the portal asks again and the answer is saved over it; unknown fields
  are ignored), `get(kind)`, `set(kind, token)` (`None` forgets it; an empty token is no token),
  `is_empty`, `save(path)`: written with permissions 0600 to a temporary file that is renamed,
  never half written, keeping the permissions when saved again; with no tokens the file is deleted.
- `write_private`: creates a file readable only by the user (0600 on Unix) and writes the bytes.
- `restore_tokens_path`: `portal.json` in the data directory.
- `share` (`load_restore_tokens`, `saved_restore_token`, `remember_restore_token`,
  `restore_token_sink`): the tokens saved in the data directory, the one passed to the portal so it
  does not ask, saving (or forgetting) a token (a failure is only logged: capture is already running
  and only the memory would be lost), and the capture backend's sink that saves straight to the
  data directory (the console; the app goes through its state so Settings sees it at once). Without
  the portal (not Linux) the same functions do nothing: no tokens, nothing to save, no sink.

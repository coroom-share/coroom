# coroom desktop: `account`

## overview

Accounts: `coroom login`, `logout`, `whoami`, `friends` and `invite`, and each server's
credentials. The platform-independent logic (each server's session, the API calls) is in
`coroom_session::account` and re-exported here; this module adds the desktop parts. Items carry no
doc comments: documentation lives in this spec.

- **Credentials** (`store`): `AccountStore` implements `AccountStorage`. Each server's session
  token (with the user, the certificate fingerprint if pinned and the TCP port of the fallback) is
  kept in the system keyring (`coroom` / `server:<host>`) or, without a keyring, headless or with
  `--data-dir`, in `servers/<host>.json` (`0600`) in the data directory. The last server used is in
  `servers/last` (no secrets) so `--server` need not be repeated. `AccountStore::new`
  follows `--data-dir` and `--headless` (the same rules as the identity, see `load_identity`).
  `device_name`: the computer's name for the device (`HOSTNAME`, `COMPUTERNAME` or
  `/etc/hostname`).
- **Login** (`login`): asks for user and password on the console without echo (or `--user` and
  `--password-stdin`), presents the public key of the computer's identity and signs the server's
  challenge (`ApiClient::login`); with `--invitation CODE` it first creates the account with the
  code. `prompt_line` reads a line after a prompt on standard error; `prompt_password` reads without
  echo (or from standard input with `--password-stdin`).
- `AccountOptions`: `--server` (the last one if missing), `--trust-fingerprint` (the one saved at
  sign-in if missing), `--tcp-port` of the HTTP/2 fallback, `--data-dir`, `--headless` (no
  keyring). `AccountOptions::server_options` gives the server, fingerprint and TCP port without the store.
  `session` loads the saved session of the options' server.
- `LoginOptions`: the common options, invitation code, user name, display name of the new account,
  password from standard input and device name (default: the computer's).

## commands

- `login`: creates the account with the invitation if any, signs in and saves the token.
- `logout`: revokes the token on the server and deletes the credentials.
- `whoami`: user, device and relay use (`human_bytes` for the quota).
- `friends` with `FriendsAction`: `list`, `add` (request; if they already asked you, you become
  friends), `accept` (their request), `remove` (a friend, or withdraw or decline a request); each
  takes the friend's name and the account options. Test `cli::tests::more::account_commands_parse`.
- `invite NAME --code CODE`: invites an online friend to your room from another signaling session
  (the room must be yours).

## for the UI

The same operations without a console and with structured data:

- `sign_in`: signs in without asking anything (the UI already did): creates the account first when
  `invitation` (`(code, display name)`) is given, links this computer and saves the credentials.
- `resume`: the saved session of the options' server, checked with the server (`GET /me`): the
  device name and the fingerprint of the computer's identity.
- `upload_avatar` uploads the own avatar (the PNG already prepared by `crate::avatar::prepare`) and
  returns the version the server gave it; `remove_avatar` removes it.
- `avatar_change_text`: the text of a failed avatar change; the server's per-minute change limit
  (`too_many_requests`) uses the catalog's text, other API errors the server's.
- `friend_text`: the sentence of a failed friend action by `FriendError` kind (`errors.ftl`:
  `error-no-such-user`, `error-no-such-request`, `error-not-friends`; the rest through
  `account_text`); `friend_change_text`: the toast of a done one (`home-friend-*`). Test:
  `account::tests::friend_results_are_sentences_of_their_kind`.

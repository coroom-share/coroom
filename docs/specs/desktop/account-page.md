# coroom desktop: account (`ui::screens::account`)

## overview

Account: what used to be in the avatar menu and in Settings → Account, as a rail page. Items carry no
doc comments: documentation lives in this spec.

Who you are (your seat with the lamp of the server connection, name, username and this computer), the
server on one line with "Change server" and "Sign out" (its state, certificate and diagnostics are in
Settings → Server and network), the account's devices, the safety numbers of the people you know
and, folded under "Security details", the long fingerprint of this computer's identity. The actions
are the usual ones: unlinking a device or viewing a safety number go through the settings messages
(`settings::Msg`), which hold the same logic.

## state and update

- `State { details, details_at }`: "Security details" unfolded, and when it was unfolded or folded
  (it grows or folds with its height).
- `Msg::ToggleDetails`: unfold or fold "Security details".
- `update(app, msg)`.
- `on_open(app)`: what opening the page asks for: the account's devices (the previous list stays in
  view while the new one arrives).
- `details_shown(app)`: how unfolded "Security details" is (0 folded, 1 open), with its curve.
  `animating(app)`: "Security details" is opening or folding. `on_settings(msg)`: wraps a settings
  message.

## view

- `view(app)`: the page.
- `profile`: who you are: your seat with the lamp of the server connection (and the state, in words,
  at the end of the row), name, username and computer; below, the avatar row.
- `server`: the account's server on one line with "Change server" and "Sign out". Its state, the
  certificate and the diagnostics are in Settings → Server and network: each thing in a single place.
- `ago(unix, now)`: how long ago, rounded (it does not change every second). `now_unix()`.
- `devices`, `peers`, `copy_row` (`view/lists.rs`): the account's devices, with "Unlink" on those that
  are not this one (a failed load or unlink shows the `account_text` sentence; a done unlink says
  `account-device-signed-out`); the safety numbers of the people you know ("View" opens each one); a monospace
  value with "Copy", in a row.
- `security_details` (`view/security.rs`): "Security details", folded: the long fingerprint of this
  computer's identity (the server certificate's is in Settings → Server and network). It opens with
  its height; what is below does not jump.

## files

All under `apps/desktop/src/ui/screens/account/`. `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `state.rs` | `State`, `Msg` |
| `update.rs` | `update`, `on_open`, `details_shown`, `animating`, `on_settings` |
| `view.rs`, `view/*.rs` | `view`, profile, server, time helpers; devices, peers and copy rows; security details |
| `shots.rs` | Screenshot scene: the page with the devices loaded and "Security details" open |
| `tests.rs` | Unit test of a private item |

## tests

- Unit (private items): `account/tests.rs` (security details fold with their height).
- Integration (public API): `apps/desktop/tests/account_page.rs` (opening the account loads the
  devices once), with the helpers of `apps/desktop/tests/common/host.rs`. The end-to-end account test
  stays in `apps/desktop/tests/account.rs`.

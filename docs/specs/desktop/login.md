# coroom desktop: server and sign-in (`ui::screens::login`)

## overview

Screen 1: server and sign-in. Items carry no doc comments: documentation lives in this spec.

The list of recent servers; "Add server" with the live check (version, UDP and certificate, with
"Trust" when it is self-signed); sign-in (username, password and the name of this device) or a new
account with an invitation code. Server errors read inline as a translated sentence of their
kind (`account::account_text`: `errors.ftl`; the raw error goes to the log): “Couldn’t connect:
…”, “Couldn’t sign in: …”, “Couldn’t restore the saved session: …”.

It is the first thing seen of coroom: the brand, centred, and below it one plain form per step, in a
single card (the server report is rows of that same card, not another one inside). At the top a strip
without background (there is no rail here): "←" to go back one step (also Alt+← or the mouse "back"
button, `back`) and the diagnostics. The main action of each step sits bottom right.

## state

- `BRAND_MARK` (44): side of the brand above the form. `FORM_PADDING`: inner margin of the form cards.
- `Step::{Servers, AddServer, SignIn}`: recent servers; add one; sign in (or create the account).
- `Probe::{Idle, Checking { url, since }, Done { url, probe }, Failed(error)}`: the server check: not
  checked; checking (which URL, since when); it answered (what it said); it did not answer.
  `is_checking()`.
- `FieldErrors { username, password, password2, code, device }`: field validation errors;
  `is_empty()` when there are none.
- `State`: the step; the URL being typed and its error; the check; whether the user trusted the
  self-signed certificate; the chosen server; username, password, repetition (new account), display
  name (new account), the name of this device and the invitation code; new account with a code;
  waiting for the server; restoring the saved session at startup; since when the server is awaited
  (with `busy` or `restoring`: it animates the bar and, if slow, says how long it has been silent);
  the server error; validation errors; server answers no longer awaited (`Msg::CancelWait`), dropped
  when they arrive. `State::new(settings)`: the initial state with the known servers.
- `Msg::{AddServer, Choose, StayHere, Forget, Url, Check, Trust, Continue, Back, Username, Password,
  Password2, DisplayName, Device, Code, ToggleInvitation, Submit, CancelWait}`: go to "Add server";
  choose a known server; go back to the open account without changing server; remove a known server
  from the list (asks first); the URL; check; trust the certificate; continue with the checked server;
  back; the form fields; toggle new account; submit; stop waiting for the server (on signing in or
  restoring the saved session): back to the previous step, and the answer, if it arrives, is dropped.

## checks

- `normalize_url(input)`: a server address normalised: `coroom.example.com` →
  `https://coroom.example.com`; empty, `http://` (`login-https-only`) or an address with no host
  (`login-address-not-valid`, the parse error goes to the debug log) are errors.
- `grouped_fingerprint(fingerprint)`: in groups of four, upper case (without the `:` it is sometimes
  copied with). `fingerprint_lines(fingerprint)`: in lines of eight groups of four, to compare at a
  glance with the one the server prints (a SHA-256 fingerprint, 64 digits, reads in two lines).
- `validate(state)`: validates the form.
- `silent_seconds(state, now)`: whole seconds the server has been silent, from the third on (before
  that the bar is enough).

## update

- `update(app, msg)`: choosing the open account's server goes back to it; with a saved session one
  signs in without the password, otherwise it is asked for. On `CancelWait` the request goes on
  elsewhere; its answer no longer counts.
- `stay_here(app)`: back to the open account (after "Change server").
- `on_event(app, event)`: network results for this screen. The answer to a cancelled wait changes
  nothing. When the app is older than the server the new version is looked up for the notice button.
  Choosing a server without a saved session goes to signing in; when the chosen server's saved
  session is no longer valid, the password is asked for.

## navigation

- `can_go_back(app)`: there is a step to go back to: the open account (from "Change server") or the
  server list. `back(app)`: goes back one step (the bar arrow, Alt+← or the mouse "back" button).
- `forget(app, url)`: removes `url` from the list (already confirmed): its saved session on this
  computer goes with it and, if it was the last one used, so does restoring it on start. Without
  servers, the next step is adding one.

## view

- `view(app)`: the screen. Every step (server list, adding a server, signing in, restoring the
  session) and its error banner are 440 px wide (`size::NARROW`), as design.md sets for sign-in
  cards.
- `header`: the top strip without its own background: "←" (when there is somewhere to go back) and
  the diagnostics. The brand is on the page, once. `on(msg)`; `form_card`: a form card, a single plane
  with the `FORM_PADDING` margin. `phase`: the waiting bar phase. `waiting(app, label, lead)`: the one
  waiting block of signing in and restoring the session: the label, a full-width bar, "The server
  is not answering yet (N s)" left-aligned after a while without answer, and the action row (`lead`,
  then "Cancel" on the right).
- `servers` (`view/servers.rs`): the list; each row's address goes without the default
  `https://`, so it fits on one line beside the badge and the menu. Without waiting any more: to the list, to choose another or
  try again. The open account's server is not removed from here: first sign out. Going back to the
  open account (when coming from "Change server") is the bar's "←".
- `add_server`, `report_row` (`view/add_server.rs`): different versions say who must update, above the
  card; the server report is rows of the same card, after a rule. A failure sits by the field in the
  error tone, with "Retry" beside it. With another version nothing can go on: of the report only the
  version row (network and certificate change nothing until updating) and "Check" stays in view to
  repeat it later. The main action is always the step due: check; with an own certificate not trusted
  yet, trust (checking again stays beside it, plain); and continue. A report row: icon, title,
  explanation and what its state says at the end, with the form margin.
- `probe_report` (`view/probe.rs`): what the server answered, in rows: version, network and
  certificate, each in its tone (what is fine in green; what is worth knowing in amber; what is
  incompatible in red). Not trusted yet, amber; trusted, green and said. "Trust" is the step's main
  action, at the foot of the card.
- `sign_in` (`view/sign_in.rs`): the form; the other path (create the account with a code, or sign in
  with the one you have) sits left of the main action as a link, not a second button.

## files

All under `apps/desktop/src/ui/screens/login/`. `mod.rs` holds the shared imports and re-exports;
child modules use `super::*`.

| File | Responsibility |
|---|---|
| `state.rs` | Constants, `Step`, `Probe`, `FieldErrors`, `State`, `Msg` |
| `checks.rs` | `normalize_url`, `grouped_fingerprint`, `fingerprint_lines`, `validate`, `silent_seconds` |
| `update.rs` | `update`, `stay_here` |
| `events.rs` | `on_event` |
| `navigation.rs` | `can_go_back`, `back`, `forget` |
| `view.rs`, `view/*.rs` | `view`, header and helpers; servers, add server, probe report, sign in |
| `tests.rs`, `tests/*.rs` | Unit tests of private items |

## tests

- Unit (private items): `login/tests/servers.rs` (removing a server asks first and then forgets its
  session; adding a self-signed server needs trust) and `tests/sign_in.rs` (the form validates before
  asking the server; signing in opens home and remembers the server; switching server keeps the
  account and back returns to it; a wait can be cancelled and its late answer is dropped; choosing
  another server resumes its saved session first).
- Integration (public API): `apps/desktop/tests/login_urls.rs` (URLs are normalised; fingerprints
  are grouped and split in lines).

# coroom desktop: help and diagnostics (`ui::readiness`)

## overview

Settings → Help and diagnostics, the first entry in Settings, says before a room whether this
computer can share and join. The checks and their failures are `coroom_session::readiness`
(docs/specs/session/readiness.md); this module shows them (a message only when something fails,
at most 8 words, only Coroom's own actions). Nothing blocks: Share and Join stay enabled.

Items carry no doc comments: documentation lives in this spec.

## running

- `refresh` runs the checks off the UI thread (`Effect::CheckReadiness`: the checks, the chosen
  microphone, output and controller, whether a remote control token is saved, and whether to
  sample the connected controllers). Their rows turn `Checking` (spinner) until `Msg::Results`.
  One run at a time (`State::running`).
- When: on reaching Home (start-up and every return), when the window gains focus on Home, and
  on "Check again" (`Msg::CheckAgain`).
- Outside a room the backend samples the controllers with a short-lived `NoLink` capture (300 ms);
  inside a room `ControllerChosen` is not re-run, so the room's own capture is not disturbed.

## page (`page`)

- "Check again" at the top; Share (`Side::Host`) and Join (`Side::Guest`) sections, both visible.
- Each row: a lamp (grey checking, green ready, red failed), the check's name (`label`), and on
  the right "Ready" (for the chosen controller, " · its name", no player number), the spinner, or
  the failure sentence (`failure_text`) with its `Fix` button: Allow; Choose (`ChooseDevice` opens
  Audio and voice, `ChooseController` opens Controllers).
- Allow (`Effect::AllowRemoteControl`) runs the system permission off the UI thread
  (`readiness::allow_remote_control`). `Msg::Allowed(Ok(token))` saves the token in
  `RestoreTokens::input` and checks again; `Err(Refused)` leaves the row red with
  `RemoteControlRefused` (no button, no advice); `Err(Unavailable)` shows
  `RemoteControlUnavailable`.
- Logs: "Copy report" copies the report and reads "Copied" for `COPIED_FOR` (2 s); "Open log
  folder" opens the log directory.
- Rows carry the Settings row id (`row_id`; the Join audio row adds the section name).

## Home

- Share card: no room open and a failed Share check → `pending_line(Side::Host)` instead of the
  room state. Join card: a failed Join check and no code error → `pending_line(Side::Guest)` under
  the field. "Open diagnostics" (`Msg::Open(side)`) opens the page and marks the first failing row
  (warning tint) until it is ready or "Check again" runs. Keyboard focus cannot rest on a row
  (iced 0.14 buttons and containers are not focusable), so the row is marked instead.

## items

| Item | Contract | Tests |
|---|---|---|
| `State`, `State::status`, `State::pending`, `refresh`, `Msg::Results` | Rows checking until results; one run at a time; a side is pending when a check failed | `ui::readiness::tests::check_again_runs_every_check_off_the_page_and_results_land_on_the_rows` |
| `Msg::Act`, `Msg::Allowed` | Allow saves the token and checks again | `ui::readiness::tests::allow_saves_the_remote_control_token_and_checks_again` |
| refused | stays red, no action | `ui::readiness::tests::a_refused_permission_stays_red_without_an_action` |
| `State::copied`, `COPIED_FOR`, `Msg::CopyReport` | "Copied" for 2 s | `ui::readiness::tests::copy_report_says_copied_for_a_moment` |
| `Msg::Open`, `State::marked`, `Msg::OpenLogFolder` | Opens the page on the first failing row | `ui::readiness::tests::open_diagnostics_marks_the_first_failing_row_until_it_is_ready` |
| `failure_text`, `label` | Every failure fits in 8 words | `ui::readiness::tests::every_failure_fits_in_eight_words` |
| `update`, `row_id`, `pending_line`, `page` | As above | scenes |
| scenes | `--check readiness`: `18-help-ready`, `-failures`, `-join-failures`, `-checking`, `-copied`, `-marked`, `18-home-pending` | `cargo run -p coroom -- --check readiness` |

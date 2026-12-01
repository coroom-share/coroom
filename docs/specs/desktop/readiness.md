# coroom desktop: help and diagnostics (`ui::readiness`)

## overview

Settings → Help and diagnostics, the first entry in Settings, says before a room whether this
computer can share and join (docs/guidelines.md: a message only when something fails, at most 8
words, only Coroom's own actions). Nothing here blocks: Share and Join stay enabled whatever the
checks say.

Items carry no doc comments: documentation lives in this spec.

## page (`page`)

- "Check again" at the top re-runs both sections (`Msg::CheckAgain`): every row returns to
  `Status::Running` (spinner instead of "Ready") until its result arrives (`Msg::Results`).
- Two sections, both visible: Share (`Section::Share`: remote control allowed, screen capture,
  video encoder, virtual controllers, audio devices) and Join (`Section::Join`: a controller is
  chosen, controllers can be read, video can be decoded, audio devices).
- Each row: a lamp (grey running, green ready, red failed), the check's name, and on the right
  "Ready" (plus " · detail", e.g. the chosen controller, without a player number), the spinner,
  or the failure sentence with its action button.
- Logs: "Copy report" copies the report and reads "Copied" for `COPIED_FOR` (2 s); "Open log
  folder" opens the log directory.
- Rows carry the Settings row id (`row_id`: `settings::row_id` of the check's name; the Join
  audio row adds the section name, so both audio rows differ).

## failures

| `Failure` | Sentence | `Action` |
|---|---|---|
| `NotAllowed` | Remote control isn't allowed yet. | `Allow` |
| `Capture` | Screen capture isn't working. | none |
| `Encoder` | No video encoder works. | none |
| `VirtualPads` | Can't create virtual controllers. | none |
| `Headphones` | Headphones can't be opened. | `ChooseAudio` |
| `Microphone` | The microphone can't be opened. | `ChooseAudio` |
| `NoController` | No controller chosen. | none |
| `PadsUnreadable` | Controllers can't be read. | none |
| `Decoder` | Video can't be decoded. | none |

`ChooseAudio` opens Settings → Audio and voice. Texts: `locales/{en,es}/readiness.ftl`.

## items

| Item | Contract | Tests |
|---|---|---|
| `Check`, `Section::checks` | The nine checks and their order per section | `ui::readiness::tests::a_check_is_running_until_its_result_arrives_and_check_again_resets_it` |
| `Status`, `State::status`, `State::first_failure` | `Running` until a result; the first failed check of a section | same test |
| `Failure::action` | Only Coroom's own actions | `ui::readiness::tests::only_coroom_actions_are_offered` |
| `State::copied`, `COPIED_FOR` | "Copied" for 2 s after `Msg::CopyReport`, which copies the report | `ui::readiness::tests::copy_report_says_copied_for_a_moment` |
| `Msg::Open`, `Msg::OpenLogFolder` | Open the page (from Home, for a `Section`); open the log folder | `ui::readiness::tests::diagnostics_open_on_the_help_page` |
| `State::pending`, `State::marked` | A section has a failed check; `Msg::Open(section)` marks its first failing row (warning tint) until that row is ready or "Check again" runs | `ui::readiness::tests::open_diagnostics_marks_the_first_failing_row_until_it_is_ready` |
| `pending_line` | Home's advisory line: amber lamp, "Pending items.", "Open diagnostics" (`Msg::Open(section)`); wraps as a whole on narrow cards | scene `18-home-pending` |
| sentences | Every failure fits in 8 words | `ui::readiness::tests::every_failure_fits_in_eight_words` |
| `update`, `label`, `failure_text`, `row_id` | As above | as above |
| scenes | `--check readiness`: `18-help-ready`, `-failures`, `-join-failures`, `-checking`, `-copied` | `cargo run -p coroom -- --check readiness` |

## Home

- Share card: when no room is open and a Share check failed, the footer's room state gives way
  to `pending_line(Section::Share)`. Share stays enabled.
- Join card: when a Join check failed and the code field has no error, `pending_line(
  Section::Join)` sits under the field. Join stays enabled.
- Keyboard focus cannot rest on a row (iced 0.14 buttons and containers are not focusable), so
  "Open diagnostics" marks the first failing row instead.

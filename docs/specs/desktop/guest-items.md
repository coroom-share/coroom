# coroom desktop: guest screen items (`ui::screens::guest`)

Public items of the guest screen not described in [`guest.md`](guest.md). Paths of tests are
relative to `apps/desktop/src/ui/screens/`.

## state queries (`State`, `state_flags.rs`, `state_bar.rs`)

| Item | What it does | Test |
|---|---|---|
| `State::nothing_shared` | The host said it shares nothing (`Sharing` false); unknown counts as sharing | `guest/tests/notices.rs::the_bar_says_voice_only_when_nothing_is_shared` |
| `State::video_off_shown` | The guest turned the video off and there is a picture to turn off (not when nothing is shared) | `guest/tests/input.rs::turning_the_video_off_pauses_the_input_and_keeps_the_bar` |
| `State::alert` | The room message to show over the video, if any: unreachable, connection lost, or a stall past `STALL_CUE` | `guest/tests/stalled.rs::a_lost_connection_dims_the_frame_and_ends_in_join_again`, `guest/tests/stalled.rs::a_stalled_video_is_said_over_the_dimmed_frame_until_it_is_back` |
| `State::dimmed` | A room message other than `AudioLost` shows: the frame is dimmed and the bitrate reads "—" | `guest/tests/stalled.rs::a_stalled_video_is_said_over_the_dimmed_frame_until_it_is_back` |
| `State::stall_shown(now)` | The video has been stalled for `STALL_CUE` or longer | `guest/tests/stalled.rs::a_stalled_video_is_said_over_the_dimmed_frame_until_it_is_back` |
| `State::trying_paths` | Connecting and the connection step is active: the ring spins | `guest/tests/connecting.rs::the_ring_spins_only_while_trying_paths` |
| `State::added_ms` | Median added delay of the pipeline in ms (`summary.total.p50_us`), `None` without samples | none: no caller anywhere (dead) |
| `State::bar_visible(now)` | The top bar is up: video phase, not immersive, and pointer timer running, panel or sound menu open, reconnecting, unreachable or video off | `guest/tests/input.rs::the_pointer_only_matters_to_the_interface_over_its_pieces` |
| `State::bar_hidden(now, motion)` | How hidden the bar is (0 shown, 1 gone) while it enters or leaves; `None` when it is not drawn | `guest/tests/input.rs::nothing_animates_with_the_input_taken` |
| `State::panel_drawn(now, motion)` | The side panel tab drawn and how hidden it is, also while it leaves after closing; `None` once gone | `guest/tests/notices.rs::the_panel_slides_and_the_picture_fades_in` |
| `State::cover(now, motion)` | Opacity of the last-frame cover while the picture fades in after `enter_video`; `None` when done | `guest/tests/notices.rs::the_panel_slides_and_the_picture_fades_in` |
| `State::pill_visible(now, fullscreen)` | The latency pill shows: video phase, not immersive; in full screen only with the bar or a flash | `guest/tests/pill.rs::the_pill_hides_with_the_bar_only_in_fullscreen` |
| `State::pill_flash(now)` | The level changed less than `PILL_FLASH` ago | `guest/tests/input.rs::the_pointer_only_matters_to_the_interface_over_its_pieces` |
| `State::pointer_moved(now)` | Pointer motion over the video: shows the bar for `motion::BAR_HIDE` (never in immersive mode) | `guest/tests/pill.rs::the_pill_hides_with_the_bar_only_in_fullscreen` |

## controller (`pad.rs`)

- `PadLink`: what the runner knows of the local pads: `raw` (raw access works, `None` unknown),
  the host's last `report` on the pad, the reading `error`, and `pressed` (count and last pad a
  button was pressed on, for choosing in the picker). Tests
  `guest/tests/pad.rs::your_pad_says_what_you_send_or_why_it_does_not_reach_the_game`,
  `guest/tests/picker.rs::the_pad_picker_chooses_by_click_or_by_pressing_a_button`.
- `PadStatus`: what `pad_status` returns: `tone`, `text` and the `problem` (`PadProblem`) if the
  pad does not reach the game. Why it goes converted comes from the host's note or the pad's own
  `PadNote`, as a guest sentence (`remote::guest_pad_note`, `room-pad-note-*`; `Unknown` says none). Test `guest/tests/pad.rs::your_pad_says_what_you_send_or_why_it_does_not_reach_the_game`.
- `picker_visible(app, state)`: the picker shows when there is a slot, pads are readable and
  connected, input is not paused, and it was opened by hand or none is sent and "Not now" was not
  pressed. `picker_choice(app, state)`: the marked pad: the picked one if connected, else the one
  sent, else the remembered choice if connected, else the first that looks like a gamepad, else
  the first. Test `guest/tests/picker.rs::the_pad_picker_chooses_by_click_or_by_pressing_a_button`.
- `pad_problem_short(problem, slot)`: one short line per `PadProblem` (the slot number in
  `NoPad`). Test `guest/tests/hints.rs::every_pad_problem_has_its_own_short_text`.
- `permissions_notice(before, after)`: the toast for a permission change (tone and text):
  keyboard given or removed, slot given or removed, otherwise what is allowed now; `None` if
  equal. Test `guest/tests/lifecycle.rs::leaving_asks_and_permission_changes_are_announced`.

## texts and hints

- `room_title(state)`: "Room", or the host's room when its name is known; used by the rail, the
  bar and the waiting room. Test `guest/tests/hints.rs::the_room_title_names_the_host_when_known`.
- `input_hint(app, state)`: the shortcut to take or release keyboard and mouse, only when allowed
  and not voice only. Test `guest/tests/picker.rs::the_input_hint_follows_the_permission_and_the_capture`.
- `pad_hint(app, state)`: the short controller problem beside it while a slot is given. Test
  `guest/tests/pad.rs::your_pad_says_what_you_send_or_why_it_does_not_reach_the_game`.
- `notice_text(app, notice)`: title and how-to-get-out line of a `Notice` with the configured
  shortcuts. Test `guest/tests/notices.rs::notices_say_how_to_get_out_and_go_away_after_three_seconds`.
- `pill_key(segment, parts)`: width key of a pill segment: every run of digits becomes `#`, so
  the segment keeps its widest width while numbers change but not when the text kind changes.
  Test `guest/tests/pill.rs::the_pill_key_ignores_numbers_but_not_the_kind_of_text`.
- `corrupt_video_notice(window, last_notice, errors, now)`: counts decoder errors per
  `DECODE_WINDOW`; true (warn) when a closed window has `DECODE_ERRORS_NOTICE` or more and no
  warning in the last `CORRUPT_NOTICE_PERIOD`. Test `guest/tests/pill.rs::corrupt_video_is_noticed_once_per_period`.

## who is talking (`talking.rs`)

- `talk_order(before, now)`: keeps the order of those still talking and appends newcomers. Test
  `guest/tests/talking.rs::whoever_starts_talking_goes_last_and_the_rest_keep_their_place`.
- `talking_members(state)` and `talking_names(state)`: the other members talking, in that order
  (members or their names). Test
  `guest/tests/talking.rs::the_talking_indicator_has_a_row_per_person_in_the_order_they_started`.

## public only by accident

No use outside `ui::screens::guest` (left as is): `State::bar_hidden`, `State::panel_drawn`,
`State::cover`, `State::pill_visible`, `State::pill_flash`, `State::nothing_shared`,
`State::video_off_shown`, `State::trying_paths`, `PadStatus`, `picker_visible`, `picker_choice`,
`pad_problem_short`, `permissions_notice`, `input_hint`, `pad_hint`, `notice_text`, `pill_key`,
`corrupt_video_notice`, `talk_order`, `talking_members`.

## room messages (`alert.rs`)

| Item | What it does | Test |
|---|---|---|
| `Alert` | The room messages of the guest: `Unreachable`, `ConnectionLost`, `NoVideo`, `AudioLost { input }` | `guest/tests/stalled.rs::a_lost_connection_dims_the_frame_and_ends_in_join_again` |
| `Alert::text`, `Alert::action` | The message (at most 8 words) and its only button, if any ("Join again" for `Unreachable`) | `guest/tests/stalled.rs::a_lost_connection_dims_the_frame_and_ends_in_join_again` |
| `Alert::tone`, `Alert::retrying` | The lamp tone (error when final, warning while retrying) and whether the retry arrow shows | `tests/shots.rs` (scenes `13-video-stalled`, `15-reconnecting`, `15-unreachable`) |
| `alert_view(alert)` | The centred overlay pill: lamp, retry arrow, text, button | `tests/shots.rs` (same scenes) |
| `DIMMED` | How much the frame darkens while a message shows (0.5) | `tests/shots.rs` (same scenes) |

## side panel placement (`beside.rs`)

| Item | What it does | Test |
|---|---|---|
| `panel_beside(app, state)` | The open side panel sits beside the video: video phase, not immersive, and the video keeps at least `BESIDE_MIN_VIDEO` (640 px) next to `PANEL_SPAN`; otherwise it slides over the video | `guest/tests/beside.rs::the_side_panel_sits_beside_the_video_unless_the_video_gets_too_narrow` |
| `video_reserve(app, state)` | Width taken from the right of the video, its veils, room message and talking rows while the panel is beside it; 0 otherwise | same test |
| `BESIDE_MIN_VIDEO`, `PANEL_SPAN` | 640 px; the panel width with its gaps | same test |

## audio device lost (`devices.rs`)

| Item | What it does | Test |
|---|---|---|
| `device_choices(app, input)` | The listed audio devices of that direction, for the "Choose" list | `guest/tests/devices.rs::a_lost_speaker_is_said_over_the_video_and_offers_the_devices` |
| `DEVICE_MENU_WIDTH` | Width of the audio pill and of the list under it (340 px), so both stay centred and the beak meets "Choose" | `tests/shots.rs` (scene `15-audio-choose`) |
| `MENU_ACTION_WIDTH` | Fixed width of "Choose" (88 px): the list aligns with the pill's right edge and its beak points at the button's centre | `tests/shots.rs` (scene `15-audio-choose`) |
| `State::audio_lost`, `State::device_menu` | Which direction was lost (`Some(true)` input), and whether the list is open | `guest/tests/devices.rs::a_lost_speaker_is_said_over_the_video_and_offers_the_devices` |

## session troubles (`trouble.rs`)

| Item | What it does | Test |
|---|---|---|
| `on_trouble(app, trouble, active)` | Turns a `Trouble` of the guest into its room message, or ends it | `guest/tests/trouble.rs::the_room_messages_follow_the_session_troubles`, `guest/tests/trouble.rs::no_video_waits_for_the_cue_like_a_stall` |
| `State::connection_lost` | `Trouble::ConnectionLost` is active | `guest/tests/trouble.rs::the_room_messages_follow_the_session_troubles` |

# coroom desktop: host screen items (`ui::screens::host`)

Public items of the host screen not described in [`host.md`](host.md). Unit test paths are
relative to `apps/desktop/src/ui/screens/`, integration tests to `apps/desktop/`.

## choices and state

- `ShareMode::PICKER`: the modes offered in "What to share" (Screen, Window, Nothing); the
  synthetic `Test` source is never offered. Test
  `host/tests/codecs.rs::the_picker_offers_every_mode_but_the_test_source`.
- `State::is_open`: a room exists or is starting. Test
  `tests/host_room.rs::an_open_room_is_not_left_by_accident`.
- `Fold::is_open`: a person's drop-down is open (or opening). Test
  `host/tests/people.rs::a_person_opens_only_when_the_user_asks`.
- `State::next_refresh(now)`: when the share options are looked at again (`REFRESH` after the
  last, now if never); `None` while starting or refreshing. `State::refresh_due(now)`: that
  moment has come. Test
  `host/tests/refresh.rs::the_tick_refreshes_when_never_refreshed_without_busy_looping`.
- `State::source_changed`: the chosen source differs from what the open room shares. Test
  `host/tests/live.rs::with_the_room_open_the_source_and_audio_change_live`.
- `State::audio_rows(excluded)`: one `AudioRow` per playing app (checked unless removed) plus the
  removed ones that are not playing, all keyed by normalized name. Test
  `tests/host_share.rs::sharing_the_screen_sends_every_app_but_the_removed_ones`.
- `State::game_capture(excluded)`: `GameCapture::None` for Voice only, `System` when the source
  has no per-app list, else every app except the removed. Tests
  `tests/host_share.rs::sharing_a_window_sends_every_app_but_the_removed_ones`,
  `tests/host_share_audio.rs::a_window_without_per_app_audio_sends_the_system_mix`.

## codecs (`codecs.rs`)

Also used by the Video page of Settings, so both show the same texts.

- `codec_choices()`: Automatic, AV1, HEVC, H.264. `encoder_choices()`: Automatic, NVENC, AMF,
  Quick Sync, Vulkan Video, VA-API (Linux only), Software. Test
  `host/tests/codecs.rs::codec_and_encoder_choices_start_with_automatic`.
- `codec_of(choice)`: the session codec of a choice, `None` for Automatic. Test
  `host/tests/codecs.rs::codec_of_maps_every_choice`.
- `chroma_hint_for(support, codec)`: the 4:4:4 row text: checking (no `VideoSupport` yet), not
  available (with what a guest can still decode), not with this codec, or available with the
  listed encoders. Test `host/tests/codecs.rs::the_chroma_hint_says_where_four_four_four_works`.
- `hdr_hint_for(support, codec)`: the HDR10 row text in the same cases, followed by what this
  screen shows (HDR, tone-mapped, or unknown). Test
  `host/tests/codecs.rs::the_hdr_hint_says_where_hdr_works_and_what_the_screen_shows`.
- `chroma_hint(app)`, `hdr_hint(app)`: the same for the app's `video_support` and chosen codec.
  Test `host/tests/codecs.rs::the_app_hints_follow_the_chosen_codec`.

## view

- `person_id(person)`: the widget id of a person's row (`person-me`, `person-<guest>`), used to
  find its bounds. Test `tests/room/main.rs::people_rows_stay_put`.

## public only by accident

No use outside `ui::screens::host` (left as is): `ShareMode::PICKER`, `State::source_changed`.

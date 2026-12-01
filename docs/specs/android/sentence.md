# coroom-android: sentences

What the guest says about an error crosses the bridge as a string resource name and its
arguments, never as English text: the interface shows it in its language (`res/values` and
`res/values-es`) with the same wording as the desktop catalogues, and the raw cause goes only to
the log (logcat and `coroom.log`).

```json
{"id": "error_server_failed", "args": [{"id": "error_log_place", "args": [{"id": "settings_title"}, {"id": "settings_log"}]}]}
```

- `id` is the name of a string in `res/values*/strings*.xml`; `args` fill its `%1$s`, `%2$d`…
  in order: text, a number, or another sentence (resolved first).
- "What happened is in the log" names the Settings entry that shares it (`error_log_place`: the
  `settings_title` and `settings_log` labels), so the text follows those labels.
- An unnamed guest is the `warning_a_guest` sentence.
- The interface resolves sentences in `bridge/Sentences.kt` through the table in
  `bridge/SentenceIds.kt`: the error of a call, `warning`, `ended`, `pad_state.note`, and the
  update state's `error` and `check_error`. An unknown `id` shows `error_bridge_answer`.

| Item | Contract | Tests |
|---|---|---|
| `Sentence`, `Arg` | `id` and positional `args` (text, number or sentence); `with` adds one, `logged(id)` adds the log place | `sentence::tests::failures_send_the_sentence_and_keep_the_detail_for_the_log` |
| `Failure` | A call's error: the sentence for the interface and the detail for the log; from `AccountError`, `FriendError`, `SessionError`, `ChatError` and `String`; `unknown(detail)` is `error_unknown` with the log place, for causes the interface cannot act on | same test |
| `account`, `friend`, `friend_change` | Each `AccountError`, `FriendError` and `FriendChange` | `sentence::tests::every_account_error_has_its_own_sentence`, `sentence::tests::friend_changes_carry_the_name_as_an_argument` |
| `session`, `chat` | `SessionError` by kind (network, rejected, media, encryption, chat; the rest `error_unknown`) and each `ChatError` | `sentence::tests::session_errors_follow_their_kind` |
| `audio`, `relay` | An `AudioIssue` with its `AudioError` inside; a `RelayProblem` inside `room_without_relay` | `sentence::tests::nested_sentences_explain_audio_and_relay_problems` |
| `warning`, `pad_note` | Each `SessionWarning` (27 kinds); each `PadNote` in the guest's wording, `None` for `Unknown` | `sentence::tests::unnamed_guests_are_a_guest_and_unknown_pad_notes_say_nothing` |
| `update_text` | Each `UpdateError` | `sentence::tests::update_errors_never_show_their_detail` |
| Resources | Every sentence exists in English and Spanish with as many placeholders as arguments, and in `SentenceIds.kt` | `sentence::tests::resources::every_sentence_exists_in_english_and_spanish_with_its_arguments`, `sentence::tests::resources::the_interface_resolves_every_sentence_it_can_receive` |

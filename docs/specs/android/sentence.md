# coroom-android: sentences

What the guest says about an error crosses the bridge as a string resource name and its
arguments, never as English text: the interface shows it in its language (`res/values` and
`res/values-es`) with the same wording as the desktop catalogues, and the raw cause goes only to
the log (logcat and `coroom.log`).

```json
{"id": "warning_guest_join_failed", "args": ["Ana"]}
```

- `id` is the name of a string in `res/values*/strings*.xml`; `args` fill its `%1$s`, `%2$d`…
  in order: text, a number, or another sentence (resolved first).
- Every sentence it can send has at most 8 words per sentence, in English and in Spanish, and
  never names the log or a path: the log is shared from Settings.
- An unnamed guest is the `warning_a_guest` sentence.
- "The server's identity changed." offers no action on Android: the new identity is trusted by
  signing in to that server again, which pins its fingerprint.
- The interface resolves sentences in `bridge/Sentences.kt` through the table in
  `bridge/SentenceIds.kt`: the error of a call, `warning`, `ended`, `pad_state.note`, the
  `error` of each `chat_outbox` image, and the update state's `error` and `check_error`. An unknown `id` shows `error_bridge_answer`.

| Item | Contract | Tests |
|---|---|---|
| `Sentence`, `Arg` | `id` and positional `args` (text, number or sentence); `with` adds one | `sentence::tests::failures_send_the_sentence_and_keep_the_detail_for_the_log` |
| `Failure` | A call's error: the sentence for the interface and the detail for the log; from `AccountError`, `FriendError`, `SessionError`, `ChatError` and `String`; `unknown(detail)` is `error_unknown`, for causes the interface cannot act on | same test |
| `account`, `friend`, `friend_change` | Each `AccountError`, `FriendError` and `FriendChange` | `sentence::tests::every_account_error_has_its_own_sentence`, `sentence::tests::friend_changes_carry_the_name_as_an_argument` |
| `session`, `chat` | `SessionError` by kind (network, rejected, media, encryption, chat; the rest `error_unknown`); a `JoinFailure` by its own sentence (no room, full, server silent, identity changed) and each `ChatError` | `sentence::tests::session_errors_follow_their_kind` |
| `picture` | Each `PictureError` of an attached image; an animation has its own "too large" | `sentence::tests::an_animation_that_is_too_large_says_so` |
| `audio`, `relay` | An `AudioIssue` and a `RelayProblem` by kind; their cause goes only to the log | `sentence::tests::audio_and_relay_problems_keep_their_reason_for_the_log` |
| `warning`, `pad_note` | Each `SessionWarning` (27 kinds); each `PadNote` in the guest's wording, `None` for `Unknown` | `sentence::tests::unnamed_guests_are_a_guest_and_unknown_pad_notes_say_nothing` |
| `update_text` | Each `UpdateError` | `sentence::tests::update_errors_never_show_their_detail` |
| Resources | Every sentence exists in English and Spanish with as many placeholders as arguments, and in `SentenceIds.kt` | `sentence::tests::resources::every_sentence_exists_in_english_and_spanish_with_its_arguments`, `sentence::tests::resources::the_interface_resolves_every_sentence_it_can_receive` |
| Length | Every sentence it can send, English and Spanish, at most 8 words per sentence | `sentence::tests::resources::every_sentence_it_can_send_has_at_most_eight_words` |

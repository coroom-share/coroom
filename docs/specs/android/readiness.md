# coroom-android: guest checks (`readiness`)

The Join section of Settings and the advisory line on the Join card: whether this phone can join.
Two rows, built with `coroom_session::readiness::{Check, CheckState, Failure}` from what Android
knows; nothing blocks on them and Join stays enabled.

- `Check::VideoDecoder`: fails with `NoVideoDecoder` when no MediaCodec decoder the session can use
  was reported (`set_decoders`). Sentence: `error_no_decoder`.
- `Check::ControllersReadable`: fails with `ControllersUnreadable` when a connected controller
  could not be handed to the native side. Sentence: `readiness_controller_unreadable`.
- No "controller chosen" and no audio row: the phone sends any connected controller, and the
  system routes audio, whose default never fails.
- The interface asks with `guest_readiness` (`unreadable_controllers`) at sign-in, when the
  controllers change, when the app comes back and on "Check again". "Open diagnostics" opens
  Settings with focus on the first failing row.

| Item | Contract | Tests |
|---|---|---|
| `GuestFacts` | What Kotlin knows: `unreadable_controllers` | `readiness::tests::no_decoder_and_an_unreadable_controller_fail_their_rows` |
| `guest_checks(decoders, facts)` | The two rows in page order | same test; `readiness::tests::readable_controllers_are_ready` |
| `failure_sentence(failure)` | The sentence a failed row shows | `readiness::tests::no_decoder_and_an_unreadable_controller_fail_their_rows` |
| `rows(checks)` | JSON for the interface: `check` and `failure` (a sentence, or null when ready) | same tests |

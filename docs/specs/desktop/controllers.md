# coroom desktop: controllers block (`ui::controllers`)

## overview

Settings → Controllers shows every controller this computer has, in or out of a room: a
controller connected here is forwarded as if it were connected to the other computer
(docs/guidelines.md, "Controllers"). The data comes from the input crate's
`GamepadCapture::seen()` (`SeenPad`: key, bus, state); see docs/specs/input/gamepad.md.

Items carry no doc comments: documentation lives in this spec.

## reading

- In a room, the guest's own `GamepadCapture` is read.
- Outside a room, while Settings → Controllers is open, a `GamepadCapture` with `NoLink` runs
  (it sends nothing) and stops when the page closes or a room starts.
- The runner samples it every `INPUT_SYNC` (100 ms) and sends `Msg::Seen` only when the snapshot
  changes; `Msg::Seen(None)` clears it once nothing reads.
- A capture that cannot start, or reports an error, is `Snapshot::unreadable`; the raw error goes
  to the log only.

## states (`describe`)

| `Seen` | When | Shown |
|---|---|---|
| `Looking` | no snapshot yet | "Looking for controllers…" |
| `Unreadable` | capture failed | error notice, "What happened is in the log." |
| `Nothing` | no controller seen | warning "Coroom doesn't see any controller" and three generic reasons: another app may have it open; over Bluetooth, try a cable; the manufacturer's driver may be missing |
| `Pads` | one or more | one row per controller: name, bus (USB / Bluetooth) and state |

Row states: `Active` "sending to the room" (success); `Ready` "ready" (info) with "Use this one";
rejected (warning, `CannotOpen` and `NoRawCollection` error) with the reason in words.
A row whose `last_input` is under `MOVING` (1 s) old adds "input arriving", so "seen but nothing
arrives" differs from "working". `NeedsChoice` and `NotAPad` offer "Use this one". `ReadOverHid` rows are hidden: the same
controller is listed once. No row ever names another app or store.

## messages

| `Msg` | Effect |
|---|---|
| `Seen(Option<Snapshot>)` | stored in `App::controllers` |
| `DetectAgain` | `Effect::RescanControllers` → `GamepadCapture::rescan()` of the capture in use |
| `Use(PadKey)` | the pad choice becomes that controller; `SetPadChoice` + `SaveSettings` |
| `Explain` | opens Settings → Controllers (the guest's "Why?") |

## guest

In a room, the guest's own row says "You are player N, but Coroom doesn't see any controller on
this computer." (or that controllers cannot be read) with **Why?**, which sends `Msg::Explain`.

## files

`apps/desktop/src/ui/controllers/`: `mod.rs` (types, update, `wanted`), `reader.rs` (runner side),
`describe.rs` (pure state → lines), `view.rs` (section), `shots.rs` (scenes
`19-settings-controllers`, `-none`, `-unread`). Catalog: `locales/{en,es}/controllers.ftl`.

## tests

`tests/controllers.rs`: states from snapshots, row details and offers, no app or store names in
the catalog, and the four messages.

`Reader::sync(room, wanted, choice)`: the room's capture when one is open, otherwise a local
capture of its own while `wanted` (opened once; a failure to open is remembered and shown as
unreadable); returns `Some(snapshot)` only when what is seen changed since the last call (`None`
inside means nothing to show). Test: `ui::controllers::tests::the_reader_reports_only_changes`.

# coroom desktop: named UI checks (`check`)

## overview

`coroom --check <unit>…` draws every scene of the named units offscreen, in light and dark, and
checks each one; `coroom --check --list` lists the units. A contributor runs only the units of the
screens they touched: never a wide pattern (units are exact names) and never `--check` without a
unit (it is an error that lists the units). Items carry no doc comments: documentation lives in
this spec.

| Unit | Scenes |
|---|---|
| `login` | Server list, new server, a newer protocol warning, sign in, create account, waiting states |
| `home` | Home |
| `friends` | Friends |
| `account` | Account |
| `host` | The Share screen before and with the room open |
| `guest` | The room as a guest |
| `settings` | Settings |
| `diagnostics` | Diagnostics |
| `rail` | The navigation rail at narrow and wide window sizes |
| `chat` | The room chat with images, as guest and as host |
| `controllers` | The controllers page |
| `readiness` | The readiness check |

The units are the screens' scene builders of `ui::shots` (`UNITS`, `unit_scenes`), the same
scenes as `cargo test -p coroom --test shots`, which still draws them all.

- `check::run(units, shots_dir)`: unknown units fail before anything is drawn. A missing graphics
  adapter is an error, never a skip (GitHub runners use `lavapipe`). Each scene must have one of the
  window sizes of `ui::shots` (`SIZE`, `NARROW`, `WIDE`) and more than `MIN_COLORS` distinct
  colours in a sample (an empty or textless screen has very few). Returns one line per unit, or
  every failing scene.
- With `COROOM_SHOTS_DIR` set, each scene is also written as `<scene>.png`, to look at the screens
  as the rules ask.
- `check_frame` and `distinct_colors` are the per-scene checks; `units` lists the unit names.

The exit code is non-zero when a unit is unknown, no unit is named or a scene fails.

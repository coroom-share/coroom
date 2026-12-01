# coroom desktop: `logging`

## overview

Logging to standard error (`RUST_LOG` picks the level; warnings and errors by default) and, in the
app and the commands that open sessions, also to a file in the data directory
(`<data>/logs/coroom.log`), always with coroom's `info` level and the warnings of the rest
(`FILE_FILTER`). On Windows the window has no console: the file is what is sent when asking for
help. Items carry no doc comments: documentation lives in this spec.

At start the previous log moves to `coroom.1.log` (one run is kept); when the current one passes
`MAX_LOG_BYTES` (10 MiB) it rotates the same way and continues in a new one. If it cannot rotate it
keeps writing to the same file: better long than lost. On Windows `rename` does not replace an
existing file, so the old one is deleted first.

- `log_dir` (`<data>/logs`), `log_path` (this run's log), `previous_path` (the previous run's).
- `LogFile`: a log file with a size cap; `LogFile::create(path, max)` opens a new one (the previous
  moves to `coroom.1.log`) and rotates past `max` bytes. `LogWriter` is what each event writes
  through.
- `init(to_file)`: starts logging; with `to_file`, also to `log_path` (if it cannot be opened, a
  warning goes to standard error and it continues without it). Returns the path of the file in
  use. It logs where FFmpeg was loaded from (in the Flatpak, the `codecs-extra` extension or the
  Platform) before the encoder probe, in case a driver or library brings it down.
- `log_panics`: panics also go to the log (without a console on Windows they would be lost).

## tests

A 64-byte cap: the first line stays in the previous file and the second in a new one.

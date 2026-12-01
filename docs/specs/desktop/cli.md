# coroom desktop: the `coroom` binary (`cli`)

## overview

`main.rs` only calls `cli::run`. The command line is in English (clap's own help and errors); each
command's and option's help is a `help`/`about` attribute next to it. Items carry no doc comments:
documentation lives in this spec.

| Command | Does |
|---|---|
| (none) | Opens the app (`coroom_desktop::ui`) |
| `doctor` | Prints the system report ([`doctor.md`](doctor.md)) |
| `probe` | Local latency test, with or without a window ([`probe.md`](probe.md)) |
| `host` | Opens a room and shares the screen (or the synthetic source) ([`remote.md`](remote.md)) |
| `join` | Joins a room by code, or waits for a friend's invitation, and shows the host's screen |
| `login`, `logout`, `whoami`, `friends`, `invite` | Accounts ([`account.md`](account.md)) |
| `--check <unit>…`, `--check --list` | Named UI checks ([`check.md`](check.md)); they take no command |

`probe` and `join` with a window use the app's room screen (`windowed`); closing it prints the
summary.

## start-up (`run`)

1. The Vulkan Video probe runs in a child process (`coroom doctor` and start-up): when this
   process is that child it does its check and exits; otherwise the isolated probe is enabled.
2. A prepared, uninstalled new version (Windows portable zip) is installed before anything else
   and opened with the same arguments (`update::on_startup`).
3. Arguments are parsed; a parse error, `--help` or `--version` prints clap's text and exits.
4. Logging (`init_logging`): to standard error (standard output stays for the commands' output;
   `RUST_LOG` picks the level, warnings and errors by default) and, when `logs_to_file`, also to the
   log file ([`logging.md`](logging.md)). Only the app and the commands that open sessions write
   the file; `doctor` and the account commands do not, so they never rotate the last session's log.
5. The codec probe is cached in the data directory and reused while the machine does not change
   (about 13 s less when opening the first room on an NVIDIA GPU); `doctor` always probes for real
   and refreshes the cache. The server address that answers (IPv4 or IPv6) is remembered so the one
   that does not answer is not tried first on every start.
6. With a room open, other processes' new-version downloads wait. After the window closes,
   "Restart and update" opens the new version. Ports the room opened on the router are deleted on
   separate threads, which are waited for, otherwise the process would exit and leave them open.

## arguments (`command`, `account_args`, `host_args`, `join_args`, `probe_args`, `codec_args`)

- `HostCodecArg` (`auto`, the best shared with the guests; `av1`, `hevc`, `h264`), `CodecArg`
  (`probe`: `h264`, `hevc`, `av1`), `EncoderArg` (`auto`, `software` = SVT-AV1 or OpenH264,
  `vulkan`, `nvenc`, `amf`, `qsv`, `vaapi`), `DecoderArg` (`auto`, `software` = dav1d, OpenH264 or
  FFmpeg's `hevc`, `vulkan`, `nvdec`, `d3d12va`, `d3d11va`, `vaapi`), `SourceArg` (`synthetic`,
  `screen`) and `HostSourceArg` (also `none`: a voice and chat room).
- `parse_ptt` checks the `--ptt` key name.
- `HostArgs::options` leaves the bitrate uncapped (each guest's rate control climbs to what its link
  gives). `JoinArgs` with an input script and no `--frames` ends with the script; the script is
  headless only; without `--server` the last one is used and without a code it waits for
  invitations.

## running (`session`, `host_join`, `probe_args`)

- `print_result` prints a command's text or its error. `wait_for_enter` waits for Enter (or the
  input closing) while the probe runs. `print_summary` prints the table or JSON.
- `report_end`: the session summary, if there was one, then the reason when it ended by an error
  (the host closing the room): it then exits with an error but keeps its latency table. `end_code`
  maps the reason to the exit code.
- `host`: the portal permission remembered from a previous run means the system dialog appears
  once, not on every run ([`portal.md`](portal.md)); the console also works with `--frames`, the
  session ending by itself when they are sent.

## library modules (`icon`, `inhibit`)

- `icon::window_icon()`: the app icon (`packaging/icons/coroom-256.png`, embedded) as the window
  icon; `None` if it does not decode. Test `tests/icons.rs::the_window_icon_decodes`.
- `inhibit::IdleInhibitor`: keeps the screen from locking or sleeping while a stream lasts.
  `IdleInhibitor::start(reason)` does it on its own thread (`coroom-inhibit`): the `Inhibit` portal
  on Linux (idle, with `reason`; each call waits at most 5 s, a portal that refuses or does not
  answer is a warning in the log), `SetThreadExecutionState` on Windows (display and system
  required), nothing elsewhere. Dropping it releases the inhibition on that thread and never
  waits. Tests `tests/inhibit.rs::dropping_the_inhibitor_never_waits_for_the_portal` and, by hand
  with the desktop portal, `tests/inhibit.rs::the_desktop_accepts_the_inhibition` (ignored).

## tests

`cli/tests.rs` and `tests/more.rs`, `tests/more/extra.rs`: the command definition is well formed,
the help and parse errors are clap's English ones, and every command and option parses to the
expected options (defaults included).

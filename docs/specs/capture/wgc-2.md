# coroom-capture: wgc::capturer::session, wgc::capturer::fullscreen

## wgc::capturer::session

- `start_monitor(id, window)`: capture of the monitor with that id (or the first one), via
  `CreateForMonitor`; `window` keeps the original window after a fullscreen fallback.
- `start_window(id)`: `TargetLost` if the window does not exist (or vanished during
  `CreateForWindow`). Logs which window, its size and whether it is minimized (a minimized window is
  not redrawn and WGC repeats its last image).
- `begin(item, source, window, watch)`: every step logs, so a hung start (seen with an exclusive
  fullscreen game) shows where it stopped. Creates the pool (format and buffer count per HDR/GPU),
  session, disables border and cursor capture (only exist on recent versions: if they fail, capture
  has border or cursor), sets `MinUpdateInterval` to 1 ms (10 000 × 100 ns: Windows 11 24H2 throttles
  delivery by default; earlier versions lack it and already deliver at display rate; `FramePacer`
  picks the cadence), registers `FrameArrived` (errors go to the mailbox) and `Closed` (→
  `TargetLost`), starts capture, unwinding handlers on failure, and registers in `ACTIVE` with a new
  generation. With `watch`, arms the fullscreen heuristic.

## wgc::capturer::fullscreen

`check_window()`: if the captured window closed → `TargetLost`. **Exclusive fullscreen heuristic**:
some games in exclusive fullscreen give black frames (or none) when their window is captured. While
no content has been seen, if 2 s (`FULLSCREEN_GRACE`) have passed since start, the window is in the
foreground and covers its whole monitor, and

- on the CPU path, every frame received was black (8 × 8 grid sample of each), or
- on the zero-copy path (GPU textures, where reading pixels would force syncing the context with the
  encoder), no frame has arrived,

capture silently switches to the monitor holding the window (`MonitorFromWindow`), with the same
pool settings and options, and a warning is logged. The first frame with content (CPU) or the first
frame at all (GPU) disarms the heuristic. After the switch, if the window closes, capture also ends
with `TargetLost`.

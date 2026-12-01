# coroom-testkit

## coroom-testkit

Test helpers (dev-dependency only). Tests come in two classes:
- Functional: failure means the app does not work; plain `assert!`, fails CI.
- Timing: latencies, rates, bitrates, gaps or quotas that depend on how loaded the machine is (a busy runner wakes a
  thread several ms late through no fault of the code). Use `timing_assert!`: out of threshold → warn, test goes on.

- `timing_assert!(cond[, fmt, args…]) -> bool`: if `cond` is false, calls `timing_failed(file!(), line!(), msg)`
  (default message: the stringified condition); returns whether it held. Example:
  `let p95_ms = 12.0; timing_assert!(p95_ms < 20.0, "p95 of {p95_ms} ms")` (now an integration test).
- `timing_failed(file, line, message)`: reads `COROOM_TIMING_REPORT` (report file path) and `COROOM_TIMING_STRICT`
  (set and not `0` → strict), then records.
- `record`: message newlines/tabs become spaces (one line per warning); prints
  `timing warning at FILE:LINE (TEST): MSG` to stderr; appends `FILE:LINE<TAB>TEST<TAB>MSG\n` to the report in a
  single write (parallel tests append to the same report); CI turns it into annotations and a summary. Strict mode
  panics `timing threshold exceeded at FILE:LINE: MSG` (to measure on a quiet machine).

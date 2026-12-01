# coroom desktop: figures for the interface (`ui::stats`)

Numbers as the interface shows them, in Spanish style: decimal comma, a space before the unit and
roundings that read at a glance. Figures that change while visible sit in fixed-width slots
(`coroom_ui::widget::figure`) measured with the widest form each can take: an 8 (the widest digit in
almost every font) in every position of every shape. Items carry no doc comments: documentation
lives in this spec. Tests: `ui::stats::tests` (inline) and `tests/stats.rs`.

| Item | What it does | Test |
|---|---|---|
| `number(value, decimals)` | fixed decimals with a decimal comma (`1,25`) | `tests/stats.rs::numbers_use_a_decimal_comma` |
| `ms` | milliseconds: `12,3 ms` below 100, `140 ms` above; `—` when not finite | `ui::stats::tests::numbers_read_in_spanish` |
| `p50_p95` | `p50 / p95` in ms from µs (`3,2 ms / 4,1 ms`) | same |
| `kbps` | bitrate: `850 kbit/s`, `8,4 Mbit/s`, `120 Mbit/s` | same |
| `percent` | one decimal and ` %` | same |
| `bytes` | `512 B`, `1,5 kB`, `1,5 MB`, `8,20 GB` | same |
| `clock` | a countdown `m:ss` (`0:42`) | `tests/stats.rs::every_figure_fits_its_widest_form` |
| `elapsed` | time live: `0:42`, `12:04`, from one hour `1:02:03` | `ui::stats::tests::numbers_read_in_spanish` |
| `elapsed_widest` | the slot for `elapsed`: `88:88` for the whole first hour, `88:88:88` after (it grows once) | same; `tests/stats.rs::every_figure_fits_its_widest_form` |
| `latency(rtt_ms)` | a link's latency, one measure and one scale across the app (the guest rows in the room, the pill, the guest bar and Diagnostics): the RTT in whole ms and its `QualityLevel::from_rtt_ms` level (RTT plus the typical pipeline, the scale the guest uses before joining); negative or non-finite RTT counts as 0 | `ui::stats::tests::latency_has_one_measure_and_one_scale` |
| `MS_WIDEST` | `["88,8 ms", "888 ms"]` | `tests/stats.rs::the_widest_forms_are_real_forms`, `tests/stats.rs::every_figure_fits_its_widest_form` |
| `KBPS_WIDEST` | `["888 kbit/s", "88,8 Mbit/s", "888 Mbit/s"]` | same |
| `PERCENT_WIDEST` | `["88,8 %"]` (up to 99.9 %) | same |
| `CLOCK_WIDEST` | `"8:88"`, countdowns below ten minutes (the UI's last a minute) | same |
| `LATENCY_WIDEST` | `"888 ms"`, up to 999 ms (beyond that it is already "Bad" and the slot grows) | same |

# coroom desktop: `localtime`

## overview

Local time for what the user sees (the time of chat messages), without new dependencies. Items
carry no doc comments: documentation lives in this spec. If the zone cannot be known, times are in
UTC.

- **Linux** (and other Unix): the zone of `TZ` (RFC 8536: `:path`, `Zone/City` under
  `/usr/share/zoneinfo`, never leaving that directory through `..`, or a POSIX rule such as
  `CET-1CEST,M3.5.0,M10.5.0/3`) or, without `TZ`, `/etc/localtime`. The TZif file (version 1, 2 or
  3) is read, the last transition before the instant is found and, past the last one, the POSIX
  rule in the file's footer applies.
- **Windows**: `ActiveTimeBias` from the registry (`TimeZoneInformation`): the minutes to add to
  local time to get UTC, now.

| Item | Does |
|---|---|
| `utc_offset(unix_s)` | Offset from UTC in seconds at that instant (local = UTC + offset) |
| `clock_hhmm(unix_ms)` | `HH:MM` in local time |
| `hhmm(unix_s, offset)` | `HH:MM` with a given offset |
| `stamp(unix_s, offset)` | `YYYYMMDD-HHMMSS` with a given offset, to name a saved file |
| `tzif_offset(bytes, unix_s)` | The offset from a TZif file; the version 1 block (32-bit times) is skipped and the 64-bit one read. Without a footer, the last transition's offset |
| `PosixTz::parse` | A POSIX rule (`std offset [dst [offset] [,start[/time],end[/time]]]`); `None` if it is not one. Without rules, the POSIX defaults (the US ones) |
| `PosixTz::offset(unix_s)` | The offset at that instant; the start is in standard time and the end in daylight time |

Rule parts (`posix`): `Day::Julian` (`Jn`, day 1–365 never counting 29 February), `Day::Zero`
(`n`, day 0–365 counting it), `Day::Month` (`Mm.w.d`: day `d`, 0 = Sunday, of week `w`, 5 = the
last, of month `m`); a `Change` is a day and the local time in seconds since 0:00 when it happens;
`duration` reads `[+-]hh[:mm[:ss]]`; `days_from_civil` (H. Hinnant's algorithm) and `year_of`
convert between civil dates and days since 1970-01-01; `local_seconds` is the local second since
1970 at which a change falls in a year.

TZif reading (`tzif`): `Reader` reads big-endian integers, `Header` holds the version and the six
counts.

## tests

July and January 2026 under the Central European rule (changes on 29 March and 25 October at 01:00
UTC), the southern hemisphere (summer from December to April), a zone without daylight time with a
`<>` name, invalid rules, and a hand-made TZif v2 file (two types, UTC+1 and UTC+2, one transition in 2000 and a POSIX footer).

# coroom desktop: diagnostics (`ui::screens::diagnostics`)

## overview

The diagnostics panel: why the room goes through the relay, every candidate tried with its result,
the link probe over the path in use, the measured latency per stage and "Copy report". It opens over
any screen (from the server badge, the latency pill or the connection panel) without cutting the
room. Items carry no doc comments: documentation lives in this spec.

`on_event` receives every event of the sessions and of `coroom doctor`, also with the panel closed,
and keeps what it needs: the route and candidates (`SessionEvent::Connected`,
`SessionEvent::Candidates`), what the router answered (`SessionEvent::PortMapping`), the link probe
(`SessionEvent::LinkProbe`), the guest latency summary (`Event::GuestStats`) and, as host, the state
of each guest (`Event::HostGuests`). Nothing is estimated: what is not measured (the usable MTU,
which `quinn` does not expose to the session) shows as "—". Leaving a room forgets its side; a guest
that leaves the host's room takes its route with it.

The copied report (`report`) is plain text without IP addresses, paths or names: addresses become
their range ("[local network]", "[public IPv4]"…) and people their role ("host", "guest 1"…), so it
can be pasted into an issue.

## state

- `PANEL_WIDTH` (860): maximum panel width. `GUEST_SEAT` (32): seat size of each guest in the host
  view.
- `Percentile::{P50, P95}`: the percentile the stages show (median or 95th).
- `Probe { kbps, lost, sent }`: what the link probe measured before the video (kbit/s delivered,
  datagrams of the train that did not arrive, datagrams of the train).
- `Route`: the route with one peer (the guest's with the host, or the host's with one guest): direct
  or relayed once connected, the other end's address (or the relay's) seen from here, every
  candidate tried with its result, why it goes through the relay (when it does and the direct path
  was tried), when the last direct attempt arrived, and the link probe.
- `Reconnecting { attempt (from 1), of, reason }`: a guest reconnection in progress.
- `GuestSide`: as guest: the route with the host, what this computer's router answered, the
  reconnection, why the room has no relay, and the last latency summary (with the link).
- `HostSide`: as host: the router answer, why the room has no relay, the route of each guest
  (candidates, relay reason and probe) and the last guest statuses.
- `State`: open over the screen; the stages percentile; the `coroom doctor` lines when they arrive;
  the same lines already filtered (without private data or names) for display, computed when they
  arrive and when what must be hidden changes, never per view; whether `coroom doctor` was asked and
  not answered yet; the guest and host sides.
- `Msg::{Open, Close, Retry, CopyReport, Percentile}`: open; close; retry the direct connection now
  (guest only: the host has nobody to call); copy the report; choose the stages percentile.
- `Side::{Guest, Host, Lobby}`: the role of this computer now (`side(app)`).

## update

- `update(app, msg)`: opening refilters the doctor lines with the names of now (friends, guests that
  arrived later) and asks for `coroom doctor` once; `Retry` only reconnects a guest that is not
  already reconnecting; `CopyReport` copies `report` and says so with a toast.
- `on_event(app, event)`: see the overview. `guest_event` and `host_event` fold each
  `SessionEvent` into its side.

## lines, routes and metrics

What is shown, the same for the screen and the report:

- `Line`: one row of the candidate list (also the router and the relay): icon, tone (`None`:
  neutral), title, explanation, address (screen only, in a discreet line; never in the report),
  the result in words and `detail`: the raw error of a failed candidate, router answer or missing
  relay, addresses scrubbed, only in the copied report (and in the log, written by `update` when the
  event arrives); the explanation is always a sentence of its kind. `ok_line`, `failed_line`, `neutral_line` build them; `class_title` and
  `no_response` name a candidate class; `candidate_line` one candidate.
- `Metric`: one figure of the link test. `widest` is the widest value it can take, so the value
  column keeps a fixed width and the label beside it does not rewrap with each measure (empty for
  values that do not change on their own); `technical` marks a value copied as is (the server
  name), in monospace; figures and states use the interface font. `widest(samples)`: the samples of a
  fixed-width slot.
- `router_line`, `relay_line`, `route_lines`: the router answer, the relay and the candidates of a
  route. `server_host`: the server for display (`coroom.example.com`).
- `relay_why(route)`: why the room goes through the relay. It is the reason the session gives,
  except when that reason only counts the candidates that errored ("1 of 4 addresses failed", with
  the other three unanswered or untried, reads as if three had worked): then it says none worked and
  what happened to each, which is what the list below shows. A reason of any other kind is not
  shown: the sentence only says it was for another reason. `relay_detail(route)` is that reason, scrubbed, for the
  report. Test: `ui::screens::diagnostics::tests::route::raw_errors_stay_out_of_the_lines_and_go_to_the_report`.
- `guest_rtt`: the guest's RTT with the host: QUIC's in the stats or, before the video, the one
  measured on entering. `guest_lines`, `guest_metrics`, `host_guest_lines`, `host_guest_metrics`:
  the rows and figures of each side; a guest's candidates come from the event (with its time) or,
  until it arrives, from its status.

## stages

- `GROUPS`: the five segments of the bar, from consecutive pipeline stages. `Captured` is the
  instant of the capture event (capture has no start mark): the first segment is capture → encoded.
- `groups(summary, percentile)`: the percentile of each segment in µs, the sum of its consecutive
  stages (`None` without samples).
- `ui_draws(app)`: the "interface drawing" stage: what the window takes to rebuild, draw and present
  the interface, with the chosen percentile; measured on this computer, with or without video.
- `totals(summary, percentile)`: total video, input, and what is added end to end (the sum of both).

## report and scrubbing

- `report(app)`: the plain-text report: candidates and results, link test, stages, version,
  system, adapter and codecs. No IP addresses, paths or names.
- `doctor_lines(lines)`: the `coroom doctor` lines that go to the diagnostics: without directories,
  log, keyring or audio device names (addresses are removed later). Top-level lines starting with
  `Data directory`, `Log` or `System keyring` are dropped; inside the `Audio` block, the device lines
  (`microphone: 'id' — name`, `output: …`, `application: …`) and the `devices` line. These are the prefixes
  `coroom doctor` prints (`apps/desktop/src/doctor.rs`): both change together.
  Each kept line goes through `translated`: a label of `doctor_labels` (the English label
  `coroom doctor` prints, top level or nested, followed by `:`) is said from the catalog
  (`diagnostics-doctor-*`); the values stay as the doctor prints them (technical, in English, as the
  section's detail says). The `coroom doctor` command itself stays English.
- `private_names(app)`: names of people, of this computer and of the server that may not leave in
  the report, with their replacement (longest first).
- `scrub(text, names)`: removes the names (as whole words, case-insensitive), user paths and IP
  addresses. `replace_word`: `name` as a whole word (no letters or digits attached).
- `scrub_addresses(text)`: replaces each IP address (with or without port, v4 or v6) with its range.
  Separators at the ends are dropped ("`:192.0.2.1.`") and, when glued to a word ("`of:192.0.2.1`"),
  what comes before the first separator.
- `refresh_doctor_text(app)`: refilters the doctor output with the names to hide now (on arrival and
  on opening, when there may be new names: friends, guests).

## view

- `section_title`, `section`: a section title with its note beside it; a section is its title with
  its content right below (sections are separated by more air than under each title).
  `SECTION_TITLE` (15) and `ADDRESS_SIZE` (11: monospace, discreet under its explanation).
- `line_view`: a candidate row: result icon, which address and what happened, the address in
  monospace and, at the end, the result in words with its tone.
- `metric_view`: a figure row: what is measured (and how) on the left and the value at the end,
  right-aligned in a slot as wide as the widest value; figures in semibold interface font, only a
  technical value (the server name) in monospace.
- `tried_detail`: when the direct path was last tried, rounded ("just now", "2 min ago") so it does
  not change every second beside the title. `route_columns`: candidates on the left, link test on
  the right. `route_banner`, `guest_banner`: why the route is what it is, with "Try again".
- `stages_card`: latency per stage: one row per stage in pipeline order with its name, a bar
  proportional to the largest (all from the same line; a 0 stage draws no bar) and the figure
  right-aligned; totals below. `STAGE_BAR` (8): bar height; `STAGE_NAME` (168): width of the stage
  name column (the longest, "capture and encoding").
- `equipment`, `guest_body`, `path_badge`, `host_body` (each guest's seat with the lamp of its route:
  green direct, amber relay or connecting; and the same route in words with its RTT at the end),
  `lobby_body`, `subtitle`, `header_badge`.
- `view(app)`: the panel the application puts over the screen.

## files

All under `apps/desktop/src/ui/screens/diagnostics/`. `mod.rs` holds the shared imports and
re-exports; child modules use `super::*`.

| File | Responsibility |
|---|---|
| `state.rs` | `Percentile`, `Probe`, `Route`, `Reconnecting`, `GuestSide`, `HostSide`, `State`, `Msg`, `Side` |
| `update.rs` | `update`, `on_event` and the per-side event folding |
| `lines.rs` | `Line`, `Metric` and the line builders |
| `route.rs` | Router, relay and candidate lines; `relay_why`, `guest_rtt`, `guest_lines` |
| `metrics.rs` | Link-test figures of the guest and of each guest as host |
| `stages.rs` | `GROUPS`, `groups`, `ui_draws`, `totals` |
| `report.rs` | `report`, `doctor_lines` and the report sections |
| `doctor_labels.rs` | `doctor_labels`, `translated` |
| `scrub.rs` | `private_names`, `scrub`, `scrub_addresses` |
| `view.rs`, `view/*.rs` | `view`: shared parts, route, stages, guest and host bodies |
| `shots.rs`, `shots/scenes.rs` | Screenshot scenes (`24-diagnostics-*`) and their sample data; each opens the dialog with its entry already past, so the scrim and the settled position are captured |
| `tests.rs`, `tests/*.rs` | Unit tests of private items |

## tests

- Unit (private items): `diagnostics/tests/route.rs` (events build the route, candidates and stages;
  the host keeps one route per guest; retry only as guest) and `tests/report.rs` (the percentile
  toggle; the copied report has no addresses nor names and carries candidates, probe and stages;
  the doctor drops paths and device names; the computer block says its labels in the UI language;
  every view renders).
- Integration (public API): `apps/desktop/tests/diagnostics_report.rs` (open asks for the doctor
  once and closes with Esc; addresses and names are scrubbed).

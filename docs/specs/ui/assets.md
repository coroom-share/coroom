# coroom-ui: icon, tag, sound, font

## icon

Icons: the [Lucide](https://lucide.dev) ones (ISC licence) the app uses, as SVG, which iced rasterises at any scale
(`resvg`) and tints with the text colour: they are monochrome.

- `Icon`: application icon enum; each variant maps to `assets/icons/<lucide-name>.svg`. `Coroom` is the brand mark:
  the two linked rings of the coroom icon (`packaging/icons/coroom.svg`) in a single colour so it is tinted like the
  rest; own drawing, not from Lucide.
- `Icon::ALL` (all variants), `svg()` (SVG bytes), `name()` (Lucide name), `handle()` (iced SVG handle).
- `icon(icon, size)`: icon of `size` logical pixels in the text colour. `icon_with(icon, size, class)`: with another
  colour (`SvgClass`).

## tag

Tags telling when a setting takes effect ("In the next room" / "On join", grey: saved for next time) and the
facts of a room row ("Host", "Watching", grey; "Talking", the only green one, as the speaking ring). In Settings rows they sit in a fixed-width column (`column`).
They are small pills without a dot, distinct from status badges (`widget::status_badge`): they do not say how
something is, but when it changes. The text comes from the app (its catalogs); here only the look.

- `When`: `Live` (green: only "Talking") and `Later` (grey: next room and every other fact). `tone()`: `Tone::Success` / `Tone::Neutral`.
- `tag(when, label)`: one line; if it does not fit, shortened with "…" and full on hover. Size `CAPTION - 1`,
  semibold, line height 14 px, padding `[2, 8]`, `ContainerClass::Badge(tone)`, cap-height centred.
- `live(label)`, `later(label)`: shorthands.
- `column(labels, current)`: the "when it applies" column of a setting row (`widget::setting_row`): fixed width, that
  of the widest of `labels` (all tags that can appear on the screen, measured with the real font), showing this
  row's tag (`current`) or empty. Tags line up in a column and the row does not change when the tag changes or is
  absent.

## sound

Interface sounds: components report what the hand does (hover, press, toggle, open, change screen…) with `cue` and
the app decides whether and how it sounds (`set_player`). Without a player (tests, screenshots) nothing happens.
Nothing blocks: the app's player only enqueues the sound and returns.

- `Cue`: `Hover { x }` (pointer enters a button, row or tab; `x` from 0 at the window's left to 1 at its right: the
  pitch rises a little left to right), `Press` (button click), `Confirm` (primary button: share, join, open the
  room), `Toggle(bool)` (switch on/off), `Open` (drop-down, panel or dialog opens), `Close`, `Navigate` (tab or
  screen change), `Copied`, `Error` (an error appears on screen).
- `set_player(Option<Arc<dyn Fn(Cue) + Send + Sync>>)`: who plays the cues (`None`: nobody). Global `RwLock`;
  poisoned lock is ignored.
- `cue(cue)`: reports `cue` to the player, if any.

## font

Fonts: the desktop one if installed, else embedded Inter (SIL OFL 1.1). `iced` (with
`cosmic-text`) loads system fonts through `fontdb`, which on Linux reads `fontconfig`.
`Fonts::detect` picks the UI family: the desktop's (e.g. GNOME `font-name` via the `Settings`
portal), else the first present in `UI_FAMILIES` (Adwaita Sans and Cantarell on GNOME, Inter, Noto
Sans on KDE, Segoe UI Variable on Windows), else embedded Inter, which is always loaded as fallback.
The monospace family (room codes, fingerprints) is chosen the same way from `MONO_FAMILIES`. The
chosen family becomes the generic `sans-serif` (and `monospace`) family of the font database, so
widgets always use the constants `UI`, `SEMIBOLD` and `MONO`. `Fonts::detect` must be called once,
before drawing anything.

- `INTER_REGULAR`, `INTER_SEMIBOLD`: embedded Inter (Latin subset, SIL OFL 1.1). `EMBEDDED_FAMILY` = "Inter".
- `UI` normal text (400); `SEMIBOLD` titles, headings, buttons (600); `MONO` codes and fingerprints.
- `UI_FAMILIES` / `MONO_FAMILIES`: families tried in order.
- `Fonts { family, mono }`: chosen fonts; `mono: None` means whatever the database provides.
  `Default` is embedded Inter without querying the system. `is_embedded()` when using Inter.
- `Fonts::detect(desktop)`: loads embedded Inter, picks families and sets them as generic.
  `desktop` is the font the desktop requests if known (`"Adwaita Sans 11"`). The desktop family name
  lives for the process (`OnceLock`). Also measures `cap_drop`. A poisoned font-system lock is
  recovered, not propagated.
- `adopt_embedded_inter` (private): makes embedded Inter the only "Inter" in the database. Its
  SemiBold is named "Inter SemiBold" without the typographic family "Inter": without this, where the
  system has no Inter (Windows, Flatpak) semibold text fell back to Regular, and where it does it
  was drawn with the system Inter of a different version and metrics. Embedded faces join family
  "Inter" and system faces with that name are removed, so it renders identically everywhere.
  Idempotent.
- `cap_drop()`: how far capitals and digits sit below the centre of their line (negative: above),
  as a fraction of the font size, with the UI font in semibold (the badge font). `cosmic-text`
  centres the font box (ascent + descent) in the line height, not the capitals, so the deviation
  depends on each font's metrics: 0 with Inter (and Adwaita Sans), a few hundredths with others.
  Read from the font when chosen (`Fonts::detect`; 0 until then, stored as `f32` bits in an
  atomic); `crate::widget::cap_centered` compensates in pills.
- `measure_cap_drop` (private): `cap_drop` of the `sans-serif` family in semibold with the same
  metrics `cosmic-text` uses to place the line; 0 if the font has no cap height.
- `cap_drop_of(ascent, descent, cap, units_per_em)` (private): descent is negative as metrics give
  it. In a line of height L the baseline falls at (L - (a + d)) / 2 + a (d positive), capitals go
  up `cap` from there and their centre is (a - d - cap) / 2 below L / 2. 0 when units_per_em is 0.
  Examples: Inter (1984, -494, 1490, 2048) -> 0; FreeSans (900, -300, 729, 1000) -> -0.0645 (above
  the centre, compensated with top margin).
- `family_of(description)`: family from a GTK or KDE font description: `"Cantarell 11"` ->
  `"Cantarell"`, `"Noto Sans,10,-1,5,50,0,0,0,0,0"` -> `"Noto Sans"`.
- Tests (`font/tests.rs`): "Inter" semibold resolves to the embedded SemiBold (not Regular, not a
  system Inter) and normal to the embedded Regular.

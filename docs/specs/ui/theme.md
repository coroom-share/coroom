# coroom-ui: theme, theme::rgb, theme::accent, theme::tone, theme::palette, theme::light / theme::dark

## theme

Theme: "the room lights". Window neutrals are tinted with the system accent colour, in light and
dark; there is no pure grey. **Only place with fixed colours** (checked by
`tests/no_fixed_colors.rs`, which exempts only `src/theme.rs`): every other module asks `Palette`.
For that reason all colour literals (`Rgb::new` constants, accent base colours, seat colours) and
the `Rgb` -> `iced::Color` conversions (`Rgb::color`, `Rgb::alpha`) and the accent constructors
that call `Rgb::parse_hex`/`Rgb::from_unit` live in the module root `theme.rs`; submodules use the
named constants.

Each plane starts from a neutral and mixes in the accent in its own measure: the window barely (3 %
light, 6 % dark), the side rail more than anything (the plane with decided colour: in light,
darker than content; in dark, the aisle, darker still) and cards stay the lightest plane. With the
slate accent the window is almost neutral; with red, warm. States are the room lamps: "exit" green
(all good), aisle amber (warning), red (error) and the red "live" pilot (`Tone::Live`, only to say
something is being shared).

The accent may come from the system (`Settings` portal on Linux, registry on Windows) with any
value; `Palette::new` adjusts it so **all text meets AA contrast** (4.5:1) with its background:
accent-as-text is lightened or darkened until it does, and the primary button background too,
with white or near-black text, whichever contrasts more (`ensure_contrast`). Tests cover the
GNOME accents and a sample of hues (`tests/contrast.rs`).

- `AA` = 4.5: minimum contrast for normal text (WCAG 2.x AA). `AA_LARGE` = 3.0: graphics and large
  text.
- `WHITE`, `BLACK`.
- Private constants: `DARK_ON_ACCENT` #1c1d22 (dark text on light accents and seat colours),
  `LIGHT_TEXT` #f5f5f7 (light text on dark planes: dark window, things over video), `NIGHT_WINDOW`
  #151518 (neutral of the dark window and everything over video in both modes), `NIGHT_SIDEBAR`
  #0a0a0c (dark rail neutral: the aisle, darkest of the window); `DAY_*` light-mode neutrals
  (window f7f7f8, sidebar ececee, text 1f2126, button e7e7eb/hover dadadf/pressed cdcdd3, border
  e0e0e5, strong border b0b2ba, outline 8c909a, neutral tone 7a7c84); `DESTRUCTIVE` c21f33 with
  hover a81a2b (light) / d42a3f (dark); tone `(solid, text)` pairs for success, warning, error,
  live in each mode.
- `SEATS`: eight seat upholstery colours of the same luminance (all carry white initials with AA)
  and spread hues, so a row of people reads as a set, not as eight loose accents. Luminance spread
  < 0.04; `button_background(seat)` leaves each unchanged with white text.

## theme::rgb
- `Rgb { r, g, b }`: 8-bit sRGB. `new`, `parse_hex` (`#rrggbb` or `rrggbb`, else `None`),
  `to_hex` (`#rrggbb`), `from_unit` (channels f64 in [0, 1], clamped; what the `Settings` portal
  gives), `color()` (iced colour), `alpha(a)` (with alpha), `luminance()` (WCAG relative
  luminance), `mix(other, amount)` (0 = self, 1 = other, clamped).
- `contrast(a, b)`: WCAG contrast ratio, 1 to 21. Example: #767676 on white = 4.54 (lightest grey
  passing AA).
- `ensure_contrast(color, against, minimum)`: moves `color` toward black or white (whichever
  contrasts more against `against`: black if its luminance > 0.18) in 2 % steps until reaching
  `minimum`; unchanged if already enough.

## theme::accent
- `Mode`: `Light` (default) or `Dark`.
- `Accent`: GNOME 47 accents (Settings -> Appearance): Blue (default), Teal, Green, Yellow,
  Orange, Red, Pink, Purple, Slate, or `Custom(Rgb)` (system accent on KDE or Windows).
- `NAMED`: the GNOME ones in their order. `rgb()`: base colour (libadwaita background value).
- `label()`: English UI name; `Custom (#rrggbb)` for custom.
- `key()`: storage key: lowercase English name (`blue`, `teal`...) or `#rrggbb`.
- `from_key(key)`: parses `key()` output; also accepts the Spanish names written by earlier
  versions (`azul`, `turquesa`...) so saved settings keep working; hex goes through `nearest`.
- `from_unit(r, g, b)`: accent from [0, 1] channels (Linux `Settings` portal).
- `from_abgr(dword)`: accent from an ABGR `DWORD` (Windows registry).
- `nearest(rgb)`: the identical GNOME accent, else `Custom`.

## theme::tone
- `Tone`: kind of notice/state: `Info` (accent), `Success`, `Warning`, `Error`, `Neutral` (grey),
  `Live` (the red pilot of what is being shared; not an error or warning: used in a dot with its
  text, never in an inline banner). `ALL` lists them.
- `ToneColors { solid, text, soft, on_soft }`: solid colour (dot, icon, border), text on window
  and card backgrounds, soft background (inline banners, badges), text on `soft`.

## theme::palette
`Palette`: complete palette for one mode and accent. Fields:
| field | meaning |
|---|---|
| mode, accent | mode; requested accent |
| window, sidebar | window background; side rail (the most accented plane) |
| card, card_hover, dialog | cards/rows/fields; card under the mouse; dialogs and menus |
| text, text_secondary, text_disabled | main; secondary (subtitles, hints); disabled (also AA: you must be able to read why it is disabled) |
| border | thin low-contrast card rule and separators |
| border_strong | stronger outline accompanying something already visible: field, hovered card |
| outline | what a control draws alone and must show by itself (3:1 against window, card, rail, dialog): empty slider track, progress and meter track, free seat, off switch, disabled outline, ticket dots |
| placeholder | empty-field example text: AA on `card` but much fainter than the value |
| focus | focused field border and focus ring |
| button, button_hover, button_pressed | normal button states |
| selected | chosen rail entry: soft accent fill on `sidebar` |
| highlight | soft accent fill on cards, dialogs, menus (hovered dropdown option, chosen card) |
| state, hover_alpha, pressed_alpha | translucent veil for flat controls on hover/press, painted over whatever plane is below so it looks the same on window, card and rail |
| accent_bg, accent_bg_hover, on_accent | accent as background (primary button, active switch), its hover, text on it |
| accent_text | accent as text (links, highlighted flat buttons, chosen destination icon) |
| destructive_bg, destructive_bg_hover, on_destructive | destructive fill and its text |
| info, success ("exit" green), warning (aisle amber), error, neutral, live (red pilot) | tone colours |
| video_backdrop | behind the video (letterbox) |
| overlay, overlay_alpha | bars/panels floating over video: the dark room colour, the same in both modes (alpha 0.86) |
| overlay_text, overlay_text_secondary | text over video |
| scrim, scrim_alpha | modal dialog veil |
| shadow | shadows (only for floating things) |
| skeleton | loading skeleton |

- `Palette::new(mode, accent)`: builds the palette (`light::palette` / `dark::palette`), adjusted
  to AA.
- `tone(tone)`: colours of a tone.
- `avatar(seed)`: background and letter colour of the seat for `seed`: a stable colour per name,
  the same everywhere and in both modes. FNV-1a plus a final multiply-mix (with `x 31` and modulo 8
  the low bits barely changed and many short names got the same colour), mapped to `SEATS` by the
  high bits.
- `Night` (private): the dark room planes for accent `base`, used by the dark window and, in both
  modes, by what floats over video. `ink` is the tint accent (base lightened to AA_LARGE against
  `NIGHT_WINDOW` if it would not stand out); `window` = NIGHT_WINDOW mixed 6 % ink; `sidebar` =
  NIGHT_SIDEBAR mixed 8 % ink. `overlay_text_secondary()` stays readable even with a white frame
  beneath the translucent bar.
- `soft_fill(surface, ink, amount, text)`: soft `ink` fill over `surface`, reduced in 2 % steps if
  needed so `text` reads on it with AA; never loops forever (stops at amount <= 0). Made public in
  this change so its test can live in `tests/theme.rs` (the colour checker forbids colour
  literals in `src/` outside `theme.rs`).
- `Filled { background, text }`, `button_background(base)`: fill with readable (AA) text: white or
  dark, whichever contrasts more; if neither reaches AA the fill is darkened/lightened.
- `readable_on_all(color, backgrounds)`: adjusted for AA on all backgrounds (all must be light or
  all dark: it always adjusts in the same direction). `graphic_on_all`: same for 3:1 graphics.

## theme::light / theme::dark
Build the palette for each mode.
- Light: ink = accent darkened to AA_LARGE against white; planes are `DAY_*` neutrals tinted with
  ink (window 3 %, sidebar 10 %, text 4 %, button 5 %...); card and dialog are white; selected =
  soft_fill(sidebar, 16 %), highlight = soft_fill(card, 12 %); hover/pressed alpha 0.07/0.12.
  "Grounds" where secondary, accent or tone text can go: the planes, the chosen fills and any of
  them under the hover veil. Tone soft = solid mixed 86 % toward card. Over video uses the `Night`
  planes; scrim and shadow are the night rail (scrim alpha 0.36).
- Dark: each plane closer to the viewer is the window with a bit more light (`lit`: card 6 %,
  dialog 10 %, button 13 %...); text = LIGHT_TEXT with 2 % ink; selected = soft_fill(sidebar,
  24 %), highlight = soft_fill(dialog, 20 %); hover/pressed alpha 0.08/0.14; tone soft = solid
  mixed 78 % toward card; scrim and shadow black (scrim alpha 0.55).

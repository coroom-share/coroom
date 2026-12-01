# Design tokens

The normative values behind [`design.md`](design.md), resolved with the default accent (GNOME
blue `#3584e4`). The code source is `crates/ui/src/theme.rs` (colors) and `crates/ui/src/tokens.rs`
(sizes); with another accent the colors change and the recipe in `design.md` holds.

## Colors

A dark value of "—" means the token is the same in both modes.

| Token | Light | Dark |
|---|---|---|
| `accent-base` | `#3584e4` | — |
| `accent-bg` | `#3986e5` | — |
| `accent-bg-hover` | `#4486d7` | `#4990e7` |
| `on-accent` | `#1c1d22` | — |
| `accent-text` | `#245a9d` | `#7fb1ed` |
| `focus` | `#2864ad` | `#68a3eb` |
| `window` | `#f1f4f7` | `#171c24` |
| `sidebar` | `#dae2ed` | `#0d141d` |
| `card` | `#ffffff` | `#252a31` |
| `card-hover` | `#f5f9fe` | `#2e333a` |
| `dialog` | `#ffffff` | `#2e333a` |
| `selected` | `#c0d3ec` | `#172f4d` |
| `highlight` | `#e7f0fc` | `#2f435c` |
| `button` | `#dee2eb` | `#353a40` |
| `button-hover` | `#d0d5df` | `#3e4349` |
| `button-pressed` | `#c2c8d4` | `#484c52` |
| `text` | `#20252e` | `#f1f3f7` |
| `text-secondary` | `#56595f` | `#b4b7bc` |
| `text-disabled` | `#616569` | `#9fa3a8` |
| `placeholder` | `#737579` | `#8d9096` |
| `border` | `#d6dae5` | `#33373e` |
| `border-strong` | `#a4adbe` | `#585c61` |
| `outline` | `#768191` | `#7b7e83` |
| `destructive-bg` | `#c21f33` | — |
| `destructive-bg-hover` | `#a81a2b` | `#d42a3f` |
| `on-destructive` | `#ffffff` | — |
| `info-solid` | `#3584e4` | `#3584e4` |
| `info-text` | `#245a9d` | `#7fb1ed` |
| `info-soft` | `#e3eefb` | `#293e58` |
| `info-on-soft` | `#2b6bb9` | `#7cafed` |
| `success-solid` | `#1e9e5e` | `#2fb872` |
| `success-text` | `#11673a` | `#86e3ad` |
| `success-soft` | `#e0f1e8` | `#27493f` |
| `success-on-soft` | `#13703f` | — |
| `warning-solid` | `#c18a16` | `#d09624` |
| `warning-text` | `#7c5100` | `#f6cf6b` |
| `warning-soft` | `#fbf2df` | `#4b422e` |
| `warning-on-soft` | `#8a5a00` | — |
| `error-solid` | `#d7263d` | `#e5484d` |
| `error-text` | `#af182a` | `#ff8f8a` |
| `error-soft` | `#f9e1e4` | `#4f3137` |
| `error-on-soft` | `#b3192b` | — |
| `neutral-solid` | `#747d8c` | `#86898d` |
| `neutral-text` | `#56595f` | `#b4b7bc` |
| `neutral-soft` | `#ecedef` | `#3a3f45` |
| `neutral-on-soft` | `#5f636a` | — |
| `live-solid` | `#f0392b` | `#ff4d3d` |
| `live-text` | `#ab2518` | `#ff9a8c` |
| `live-soft` | `#fde3e1` | `#553234` |
| `live-on-soft` | `#c22a1c` | — |
| `video-backdrop` | `#000000` | — |
| `overlay` | `#171c24` | — |
| `overlay-text` | `#f5f5f7` | — |
| `overlay-text-secondary` | `#b7b8bc` | — |
| `scrim` | `#0d141d` | `#000000` |
| `seat-1` | `#3a6fd8` | — |
| `seat-2` | `#1a7f8c` | — |
| `seat-3` | `#2e8548` | — |
| `seat-4` | `#a36600` | — |
| `seat-5` | `#c4501a` | — |
| `seat-6` | `#cf3a4a` | — |
| `seat-7` | `#c04888` | — |
| `seat-8` | `#8750c8` | — |
| `on-seat` | `#ffffff` | — |

Accents offered by the desktop: blue `#3584e4`, teal `#2190a4`, green `#3a944a`, yellow `#c88800`, orange `#ed5b00`, red `#e62d42`, pink `#d56199`, purple `#9141ac`, slate `#6f8396`.

### Tonal ramps

Eight steps in OKLCH (lightness, chroma, hue), from 15 % to 95 % lightness.

| Token | Ramp |
|---|---|
| `accent-base` | 15% 0.087 255 · 27% 0.110 255 · 38% 0.131 255 · 50% 0.155 255 · 62% 0.151 255 · 74% 0.127 255 · 85% 0.106 255 · 95% 0.087 255 |
| `accent-bg` | 15% 0.086 255 · 27% 0.109 255 · 38% 0.130 255 · 50% 0.153 255 · 62% 0.149 255 · 74% 0.126 255 · 85% 0.105 255 · 95% 0.086 255 |
| `accent-text` | 15% 0.065 256 · 27% 0.082 256 · 38% 0.098 256 · 50% 0.115 256 · 62% 0.113 256 · 74% 0.095 256 · 85% 0.079 256 · 95% 0.065 256 |
| `focus` | 15% 0.069 255 · 27% 0.088 255 · 38% 0.105 255 · 50% 0.124 255 · 62% 0.121 255 · 74% 0.102 255 · 85% 0.085 255 · 95% 0.069 255 |
| `selected` | 15% 0.021 255 · 27% 0.027 255 · 38% 0.032 255 · 50% 0.038 255 · 62% 0.037 255 · 74% 0.031 255 · 85% 0.026 255 · 95% 0.021 255 |
| `highlight` | 15% 0.010 256 · 27% 0.013 256 · 38% 0.015 256 · 50% 0.018 256 · 62% 0.017 256 · 74% 0.015 256 · 85% 0.012 256 · 95% 0.010 256 |
| `success-solid` | 15% 0.076 155 · 27% 0.096 155 · 38% 0.115 155 · 50% 0.135 155 · 62% 0.132 155 · 74% 0.111 155 · 85% 0.093 155 · 95% 0.076 155 |
| `warning-solid` | 15% 0.071 79 · 27% 0.090 79 · 38% 0.107 79 · 50% 0.126 79 · 62% 0.123 79 · 74% 0.104 79 · 85% 0.087 79 · 95% 0.071 79 |
| `live-solid` | 15% 0.116 29 · 27% 0.148 29 · 38% 0.176 29 · 50% 0.207 29 · 62% 0.202 29 · 74% 0.171 29 · 85% 0.142 29 · 95% 0.116 29 |
| `error-solid` | 15% 0.110 21 · 27% 0.140 21 · 38% 0.167 21 · 50% 0.196 21 · 62% 0.191 21 · 74% 0.162 21 · 85% 0.135 21 · 95% 0.110 21 |
| `neutral-solid` | 15% 0.013 261 · 27% 0.017 261 · 38% 0.020 261 · 50% 0.024 261 · 62% 0.023 261 · 74% 0.020 261 · 85% 0.016 261 · 95% 0.013 261 |
| `destructive-bg` | 15% 0.103 22 · 27% 0.130 22 · 38% 0.156 22 · 50% 0.183 22 · 62% 0.179 22 · 74% 0.151 22 · 85% 0.126 22 · 95% 0.103 22 |
| `seat-1` | 15% 0.090 262 · 27% 0.114 262 · 38% 0.137 262 · 50% 0.161 262 · 62% 0.157 262 · 74% 0.133 262 · 85% 0.110 262 · 95% 0.090 262 |
| `seat-2` | 15% 0.046 208 · 27% 0.059 208 · 38% 0.070 208 · 50% 0.083 208 · 62% 0.081 208 · 74% 0.068 208 · 85% 0.057 208 · 95% 0.046 208 |
| `seat-3` | 15% 0.066 150 · 27% 0.084 150 · 38% 0.100 150 · 50% 0.118 150 · 62% 0.115 150 · 74% 0.097 150 · 85% 0.081 150 · 95% 0.066 150 |
| `seat-4` | 15% 0.065 69 · 27% 0.082 69 · 38% 0.098 69 · 50% 0.115 69 · 62% 0.113 69 · 74% 0.095 69 · 85% 0.079 69 · 95% 0.065 69 |
| `seat-5` | 15% 0.085 42 · 27% 0.108 42 · 38% 0.129 42 · 50% 0.152 42 · 62% 0.148 42 · 74% 0.125 42 · 85% 0.104 42 · 95% 0.085 42 |
| `seat-6` | 15% 0.097 19 · 27% 0.124 19 · 38% 0.148 19 · 50% 0.174 19 · 62% 0.170 19 · 74% 0.143 19 · 85% 0.119 19 · 95% 0.097 19 |
| `seat-7` | 15% 0.088 350 · 27% 0.112 350 · 38% 0.134 350 · 50% 0.157 350 · 62% 0.154 350 · 74% 0.130 350 · 85% 0.108 350 · 95% 0.088 350 |
| `seat-8` | 15% 0.095 302 · 27% 0.121 302 · 38% 0.144 302 · 50% 0.170 302 · 62% 0.166 302 · 74% 0.140 302 · 85% 0.117 302 · 95% 0.095 302 |
| `window` | 15% 0.003 248 · 27% 0.003 248 · 38% 0.004 248 · 50% 0.005 248 · 62% 0.005 248 · 74% 0.004 248 · 85% 0.003 248 · 95% 0.003 248 |
| `sidebar` | 15% 0.009 256 · 27% 0.012 256 · 38% 0.014 256 · 50% 0.016 256 · 62% 0.016 256 · 74% 0.013 256 · 85% 0.011 256 · 95% 0.009 256 |
| `card` | 15% 0.000 90 · 27% 0.000 90 · 38% 0.000 90 · 50% 0.000 90 · 62% 0.000 90 · 74% 0.000 90 · 85% 0.000 90 · 95% 0.000 90 |
| `button` | 15% 0.007 267 · 27% 0.009 267 · 38% 0.010 267 · 50% 0.012 267 · 62% 0.012 267 · 74% 0.010 267 · 85% 0.008 267 · 95% 0.007 267 |
| `text` | 15% 0.010 262 · 27% 0.012 262 · 38% 0.015 262 · 50% 0.017 262 · 62% 0.017 262 · 74% 0.014 262 · 85% 0.012 262 · 95% 0.010 262 |
| `text-secondary` | 15% 0.005 264 · 27% 0.007 264 · 38% 0.008 264 · 50% 0.010 264 · 62% 0.010 264 · 74% 0.008 264 · 85% 0.007 264 · 95% 0.005 264 |
| `border` | 15% 0.008 270 · 27% 0.010 270 · 38% 0.013 270 · 50% 0.015 270 · 62% 0.014 270 · 74% 0.012 270 · 85% 0.010 270 · 95% 0.008 270 |
| `border-strong` | 15% 0.014 263 · 27% 0.018 263 · 38% 0.021 263 · 50% 0.025 263 · 62% 0.024 263 · 74% 0.021 263 · 85% 0.017 263 · 95% 0.014 263 |
| `outline` | 15% 0.015 258 · 27% 0.019 258 · 38% 0.022 258 · 50% 0.026 258 · 62% 0.025 258 · 74% 0.021 258 · 85% 0.018 258 · 95% 0.015 258 |
| `window-dark` | 15% 0.009 260 · 27% 0.012 260 · 38% 0.014 260 · 50% 0.016 260 · 62% 0.016 260 · 74% 0.013 260 · 85% 0.011 260 · 95% 0.009 260 |
| `sidebar-dark` | 15% 0.011 255 · 27% 0.014 255 · 38% 0.017 255 · 50% 0.020 255 · 62% 0.020 255 · 74% 0.017 255 · 85% 0.014 255 · 95% 0.011 255 |
| `card-dark` | 15% 0.008 257 · 27% 0.010 257 · 38% 0.012 257 · 50% 0.014 257 · 62% 0.014 257 · 74% 0.011 257 · 85% 0.010 257 · 95% 0.008 257 |
| `text-dark` | 15% 0.003 265 · 27% 0.004 265 · 38% 0.005 265 · 50% 0.005 265 · 62% 0.005 265 · 74% 0.004 265 · 85% 0.004 265 · 95% 0.003 265 |
| `overlay` | 15% 0.009 260 · 27% 0.012 260 · 38% 0.014 260 · 50% 0.016 260 · 62% 0.016 260 · 74% 0.013 260 · 85% 0.011 260 · 95% 0.009 260 |

## Typography

Sans: Adwaita Sans, Cantarell, Inter, Noto Sans, Segoe UI Variable Text, Segoe UI, Ubuntu, sans-serif. Mono: Adwaita Mono, Source Code Pro, Noto Sans Mono, JetBrains Mono, Cascadia Mono, Consolas, DejaVu Sans Mono, Liberation Mono, monospace.

| Style | Size | Weight |
|---|---|---|
| `display` | 48px | 600 |
| `title` | 26px | 600 |
| `heading` | 18px | 600 |
| `body` | 14px | 400 |
| `body-strong` | 14px | 600 |
| `secondary` | 13px | 400 |
| `caption` | 12px | 400 |
| `badge` | 12px | 600 |
| `sign-large` | 30px | 600 |
| `sign-small` | 15px | 600 |

## Shape, spacing and sizes

- Radii: `cell` 6px, `control` 8px, `card` 12px, `dialog` 16px, `pill` 999px.
- Spacing: `xxs` 4px, `xs` 8px, `s` 12px, `m` 16px, `l` 24px, `xl` 32px.
- Sizes: `railNarrow` 60px, `railWide` 200px, `content` 880px, `narrow` 440px, `control` 36px, `icon` 16px, `iconLarge` 32px, `dot` 8px, `statsPanel` 340px, `videoBar` 52px; the rail widens from 1312px.
- Seat (fractions of the side): back radius 0.42, base 0.18, initials 0.4, number 0.36, lamp 0.28 (min 8px, gap 2px); outline 1.5px; speaking ring 2px at 3px; sides 44px / 36px / 32px; label slot 68px.
- Sign cells: large 40px × 52px, text 30px, gaps 4px / 16px, radius 8px; small 20px × 26px, text 15px, gaps 2px / 8px, radius 6px; groups of 3.
- Ticket perforation: 2px dots every 6px.
- Beak of an options panel: 8px high, 16px wide.

## Shadows and motion

- Shadow `dialog`: `0 8px 28px rgba(13,20,29,0.22)` in light; black at 55 % in dark.
- Shadow `toast`: `0 4px 16px rgba(13,20,29,0.25)` in light; black at 50 % in dark.
- Shadow `menu`: `0 4px 16px rgba(13,20,29,0.15)` in light; black at 45 % in dark.
- Shadow `button-hover`: `0 2px 6px rgba(13,20,29,0.14)` in light; black at 40 % in dark.
- Shadow `button-primary-hover`: `0 2px 10px rgba(57,134,229,0.35)` in light; the accent at 45 % in dark.
- Shadow `live-glow`: `0 2px 18px rgba(240,57,43,0.45)` in light; up to 45 %, only once when sharing starts.
- Motion: `press` 60ms cubic-bezier(0.16, 1, 0.3, 1); `hover` 90ms linear; `quick` 140ms cubic-bezier(0.16, 1, 0.3, 1); `panel` 200ms cubic-bezier(0.16, 1, 0.3, 1); `screen` 260ms cubic-bezier(0.16, 1, 0.3, 1); `moment` 420ms cubic-bezier(0.16, 1, 0.3, 1); `exit` 70 % of the entry, ease-in-out; `stagger` 30ms; `stagger-menu` 15ms; `toast-life` 4s; `bar-hide` 2500ms.

## Components

| Component | Values |
|---|---|
| `button-primary` | backgroundColor `{colors.accent-bg}`, textColor `{colors.on-accent}`, typography `{typography.body-strong}`, rounded `{rounded.control}`, padding `8px 16px`, height `36px` |
| `button-primary-hover` | backgroundColor `{colors.accent-bg-hover}` |
| `button-normal` | backgroundColor `{colors.button}`, textColor `{colors.text}`, typography `{typography.body-strong}`, rounded `{rounded.control}`, padding `8px 16px`, height `36px` |
| `button-normal-hover` | backgroundColor `{colors.button-hover}` |
| `button-normal-pressed` | backgroundColor `{colors.button-pressed}` |
| `button-destructive` | backgroundColor `{colors.destructive-bg}`, textColor `{colors.on-destructive}`, rounded `{rounded.control}`, padding `8px 16px`, height `36px` |
| `button-destructive-soft` | backgroundColor `{colors.error-soft}`, textColor `{colors.error-on-soft}`, rounded `{rounded.control}`, padding `8px 16px` |
| `button-link` | textColor `{colors.accent-text}`, rounded `{rounded.control}`, padding `8px 16px` |
| `card` | backgroundColor `{colors.card}`, textColor `{colors.text}`, rounded `{rounded.card}`, padding `16px` |
| `ticket` | backgroundColor `{colors.card}`, textColor `{colors.text}`, rounded `{rounded.card}`, padding `12px 16px` |
| `ticket-accent` | backgroundColor `{colors.highlight}`, textColor `{colors.text}`, rounded `{rounded.card}`, padding `12px 16px` |
| `input` | backgroundColor `{colors.card}`, textColor `{colors.text}`, rounded `{rounded.control}`, padding `8px 12px`, height `36px` |
| `nav-item-selected` | backgroundColor `{colors.selected}`, textColor `{colors.text}`, rounded `{rounded.control}`, size `44px` |
| `badge-success` | backgroundColor `{colors.success-soft}`, textColor `{colors.success-on-soft}`, typography `{typography.badge}`, rounded `{rounded.pill}`, padding `3px 10px` |
| `badge-warning` | backgroundColor `{colors.warning-soft}`, textColor `{colors.warning-on-soft}`, typography `{typography.badge}`, rounded `{rounded.pill}`, padding `3px 10px` |
| `badge-live` | filled: backgroundColor `{colors.live-solid}` (darkened until white text reaches 4.5:1), textColor `{colors.on-destructive}`, typography `{typography.badge}`, rounded `{rounded.pill}`, padding `3px 10px`, shadow `live-glow` once when sharing starts |
| `code-cell-large` | backgroundColor `{colors.highlight}`, textColor `{colors.text}`, typography `{typography.sign-large}`, rounded `{rounded.control}`, width `40px`, height `52px` |
| `code-cell-small` | backgroundColor `{colors.highlight}`, textColor `{colors.text}`, typography `{typography.sign-small}`, rounded `{rounded.cell}`, width `20px`, height `26px` |
| `seat-row` | backgroundColor `{colors.seat-1}`, textColor `{colors.on-seat}`, size `44px` |
| `seat-list` | backgroundColor `{colors.seat-1}`, textColor `{colors.on-seat}`, size `36px` |
| `seat-compact` | backgroundColor `{colors.seat-1}`, textColor `{colors.on-seat}`, size `32px` |
| `dialog` | backgroundColor `{colors.dialog}`, textColor `{colors.text}`, rounded `{rounded.dialog}`, padding `24px`, width `440px` |

## Android

- Shapes: `extraSmall` 6dp, `small` 10dp, `medium` 14dp, `large` 20dp, `extraLarge` 28dp.
- Fallback primary (before Android 12): light `#0F5CB7`, dark `#A2C9FE`; navigation tint 0.08 light, 0.07 dark.
- Lamps light / dark: success `#037E38` / `#5ED27D`, caution `#9C6F02` / `#F1B74A`, live `#DA2A32` / `#FF766F`.
- Seat: back 0.42, base 0.18, initial 0.4, lamp 0.3 (min 12dp, ring 2dp), side 44dp, gap 8dp, fade 220ms.

# coroom-ui

Crate `coroom-ui` (`crates/ui`). Cargo description: "Coroom design system: tokens, theme, icons and iced
components." Dependencies: `iced_core`, `iced_widget` only.

## overview

Coroom design system: tokens, theme, icons and components on top of `iced` 0.14.

- The interface must feel **like Linux** (`CLAUDE.md`, "User interface"): light and dark theme with the system
  accent colour, the desktop typeface and GNOME spacing and radii; on Windows, the same with the system theme and
  accent.
- On top of that, coroom is a room (a theatre): neutrals are tinted with the accent (the room lights), people are
  seats, codes are shown as signage and invitations are tickets. Controls are the usual ones.
- Does not depend on any workspace crate (`docs/development/architecture.md` §5): the application hands it the data.
- `Renderer` = `iced_widget::Renderer`, the `iced_wgpu` one (same `wgpu::Device` as the video).
- `Element<'a, M>` = `iced_core::Element<'a, M, Theme, Renderer>`: an interface element with the coroom theme.
- `pub use style::Theme`.

Modules:

| module | purpose |
|---|---|
| `animate` | components with motion (buttons that change state with a transition, sliding content) |
| `beak` | the pointer joining a button to the options panel it opens: geometry, drawing and a wrapper for hand-built panels |
| `avatar` | seats with photo (or initials), status lamp and talking ring; a room's seat row; who-is-talking indicator |
| `editor` | style of the multi-line text field |
| `font` | desktop font or embedded Inter; monospace for codes and fingerprints |
| `icon` | monochrome Lucide icons (ISC) |
| `motion` | time-based animations honouring the motion preference (reduced, duration factor) on top of iced's; springs |
| `release` | drop-downs that pick on button release, not on press |
| `scroll` | page scrolling with an anchor (content above does not push what is being looked at) and one position per page |
| `selectable` | text that can be selected with the mouse and copied (chat messages) |
| `slot` | slots that keep their place (always-present layers and badges, fixed-width numbers) and one-line text with "…" |
| `sound` | interface sound cues |
| `style` | `Theme` and the style catalogs of iced widgets with custom classes |
| `tag` | "when does it apply" tags for settings |
| `theme` | `theme::Palette` (the only fixed colours in the code): accent-tinted neutrals, status lamps and seat colours, AA contrast guaranteed for any accent, WCAG contrast utilities |
| `tokens` | spacing (4-32), radii (8, 12, 16), type scale, sizes, the seat, signage cells and motion |
| `widget` | components (buttons, fields, lists, badges, banners, toasts, dialogs, progress, selectors, shortcuts, sidebar, header, cards, states, seats, signage code, tickets) |

## Modules

- [text](ui/text.md): `selectable`, `release`, `editor`
- [beak](ui/beak.md): `beak`, `beak::widget`
- [avatar](ui/avatar.md): `avatar`, `avatar::plan`, `avatar::row`, `avatar::speakers`
- [assets](ui/assets.md): `icon`, `tag`, `sound`, `font`
- [tests](ui/tests.md): `tests`
- [tokens](ui/tokens.md): `tokens`, `tokens::space`, `tokens::radius`, `tokens::text`, `tokens::size`, `tokens::seat`, `tokens::sign`, `tokens::ticket`, `tokens::motion`
- [theme](ui/theme.md): `theme`, `theme::rgb`, `theme::accent`, `theme::tone`, `theme::palette`, `theme::light / theme::dark`
- [style](ui/style.md): `style`, `style::shape`, `style::button`, `style::container`, `style::text`, `style::toggle`, `style::menu`, `style::icon`, `style::slider`
- [widget](ui/widget.md): `widget`, `widget::typography`, `widget::buttons`, `widget::field`, `widget::slider`, `widget::select`, `widget::seat`, `widget::code`, `widget::ticket`, `widget::badge`, `widget::notice`, `widget::state`, `widget::sidebar`
- [widget-2](ui/widget-2.md): `widget::rail`, `widget::rail::entry`, `widget::page`, `widget::settings`, `widget::slots`
- [layout](ui/layout.md): `scroll`, `scroll::anchor`, `scroll::widget`, `slot`, `slot::reserve`, `slot::reserve::widget`, `slot::one_line`, `slot::one_line::widget`
- [motion](ui/motion.md): `motion`, `motion::preference`, `motion::reveal`, `motion::spring`
- [animate](ui/animate.md): `animate`, `animate::animated`, `animate::animated::state`, `animate::button`, `animate::shift`, `animate::collapse`, `animate::switch`, `animate::segments`, `animate::tone_fade`, `animate::count`, `animate::shake`

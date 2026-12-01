# coroom desktop: system appearance (`ui::system`)

Light or dark, accent colour, desktop font and motion. Items carry no doc comments: documentation
lives in this spec.

- **Linux** (`system/portal.rs`): the `org.freedesktop.portal.Settings` portal (`ashpd`):
  `color-scheme`, `accent-color` and `reduced-motion` of `org.freedesktop.appearance`, and the font
  from `org.gnome.desktop.interface` (`font-name`) or KDE (`org.kde.kdeglobals.General`, `font`),
  subscribed to changes (`watch`). Reduced motion also counts when GNOME has animations off
  (`enable-animations`); the duration factor is KDE's `AnimationDurationFactor` (through the portal,
  as text or number, or in a KDE session the `[KDE]` section of `$XDG_CONFIG_HOME/kdeglobals`,
  `factor_from_kdeglobals`). Without the portal (minimal sessions) the theme `winit` reports. The
  portal is waited for a short time (without it the bus answers at once with an error).
- **Windows** (`system/registry.rs`): `AppsUseLightTheme` under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`, `AccentColorMenu` (ABGR)
  under `…\Explorer\Accent`, and "Show animations in Windows" with
  `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`; re-read on the window's `ThemeChanged` and on
  focus return (`reread_on_focus`), since that setting changes outside the app. Safety of the call:
  `docs/development/unsafe-desktop.md`.
- What the system does not say counts as full motion with the usual durations
  (`SystemAppearance::motion`). Settings → Appearance says the system accent
  by its translated name, "from your desktop", or "default" when the system gives none; never the
  D-Bus interface or registry key it was read from. `read` blocks briefly (one D-Bus or registry query).
- `APP_ID` (`io.github.coroom_share.coroom`): the Flatpak id and `.desktop` name, Flathub's
  `io.github.<user>.<repository>` convention with `_` before the user, since no component of a
  Flatpak id (or D-Bus name) may start with a digit. `window_attributes`: on Linux the Wayland
  `app_id` and the X11 class, so the desktop matches the window with its icon and `.desktop`, plus
  the window icon (`crate::icon::window_icon`).
- `cfg(target_os)` lives only inside this module.

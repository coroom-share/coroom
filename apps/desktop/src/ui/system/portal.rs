use std::time::Duration;

use ashpd::desktop::settings::{ColorScheme, ReducedMotion, Settings};
use coroom_ui::theme::{Accent, Mode};
use futures_util::StreamExt;

use super::SystemAppearance;

const TIMEOUT: Duration = Duration::from_secs(2);

const APPEARANCE: &str = "org.freedesktop.appearance";
const GNOME_INTERFACE: &str = "org.gnome.desktop.interface";
const KDE_GLOBALS: &str = "org.kde.kdeglobals.KDE";
const KDE_FACTOR: &str = "AnimationDurationFactor";
const WATCHED_KEYS: [&str; 4] = ["font-name", "font", "enable-animations", KDE_FACTOR];

fn runtime() -> Option<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()
}

async fn current(settings: &Settings) -> SystemAppearance {
    let mode = match settings.color_scheme().await {
        Ok(ColorScheme::PreferDark) => Some(Mode::Dark),
        Ok(ColorScheme::PreferLight) => Some(Mode::Light),
        _ => None,
    };
    let accent = settings
        .accent_color()
        .await
        .ok()
        .filter(|color| {
            [color.red(), color.green(), color.blue()]
                .iter()
                .all(|channel| (0.0..=1.0).contains(channel))
        })
        .map(|color| Accent::from_unit(color.red(), color.green(), color.blue()));
    let font = match settings.read::<String>(GNOME_INTERFACE, "font-name").await {
        Ok(font) => Some(font),
        Err(_) => settings
            .read::<String>("org.kde.kdeglobals.General", "font")
            .await
            .ok(),
    };
    SystemAppearance {
        mode,
        accent,
        font,
        reduced_motion: reduced_motion(settings).await,
        animation_factor: animation_factor(settings).await,
        source: "portal Settings",
    }
}

async fn reduced_motion(settings: &Settings) -> Option<bool> {
    let standard = settings
        .reduced_motion()
        .await
        .ok()
        .map(|motion| motion == ReducedMotion::ReducedMotion);
    let gnome = settings
        .read::<bool>(GNOME_INTERFACE, "enable-animations")
        .await
        .ok()
        .map(|enabled| !enabled);
    match (standard, gnome) {
        (None, None) => None,
        (standard, gnome) => Some(standard.unwrap_or(false) || gnome.unwrap_or(false)),
    }
}

async fn animation_factor(settings: &Settings) -> Option<f32> {
    let portal = match settings.read::<String>(KDE_GLOBALS, KDE_FACTOR).await {
        Ok(text) => text.trim().parse::<f32>().ok(),
        Err(_) => settings
            .read::<f64>(KDE_GLOBALS, KDE_FACTOR)
            .await
            .ok()
            .map(|factor| factor as f32),
    };
    portal.or_else(kdeglobals_factor)
}

fn kdeglobals_factor() -> Option<f32> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if !desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("KDE"))
    {
        return None;
    }
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".config"))
        })?;
    let text = std::fs::read_to_string(config.join("kdeglobals")).ok()?;
    super::factor_from_kdeglobals(&text)
}

pub(crate) fn read() -> SystemAppearance {
    let unavailable = SystemAppearance {
        source: "no Settings portal",
        ..SystemAppearance::default()
    };
    let Some(runtime) = runtime() else {
        return unavailable;
    };
    runtime.block_on(async {
        let settings = match tokio::time::timeout(TIMEOUT, Settings::new()).await {
            Ok(Ok(settings)) => settings,
            _ => return unavailable,
        };
        tokio::time::timeout(TIMEOUT, current(&settings))
            .await
            .unwrap_or(unavailable)
    })
}

pub(crate) fn watch(on_change: Box<dyn Fn(SystemAppearance) + Send>) -> bool {
    std::thread::Builder::new()
        .name("coroom-tema".into())
        .spawn(move || {
            let Some(runtime) = runtime() else {
                return;
            };
            runtime.block_on(async {
                let Ok(Ok(settings)) = tokio::time::timeout(TIMEOUT, Settings::new()).await else {
                    return;
                };
                let Ok(mut changes) = settings.receive_setting_changed().await else {
                    return;
                };
                while let Some(change) = changes.next().await {
                    let relevant =
                        change.namespace() == APPEARANCE || WATCHED_KEYS.contains(&change.key());
                    if relevant {
                        on_change(current(&settings).await);
                    }
                }
            });
        })
        .is_ok()
}

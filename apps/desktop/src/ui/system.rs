use coroom_ui::motion::Motion;
use coroom_ui::theme::{Accent, Mode};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SystemAppearance {
    pub mode: Option<Mode>,
    pub accent: Option<Accent>,
    pub font: Option<String>,
    pub reduced_motion: Option<bool>,
    pub animation_factor: Option<f32>,
    pub source: &'static str,
}

impl SystemAppearance {
    pub fn motion(&self) -> Motion {
        Motion::new(
            self.reduced_motion.unwrap_or(false),
            self.animation_factor.unwrap_or(1.0),
        )
    }
}

pub fn read() -> SystemAppearance {
    #[cfg(target_os = "linux")]
    {
        portal::read()
    }
    #[cfg(target_os = "windows")]
    {
        registry::read()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        SystemAppearance {
            source: t!("system-without-data-system"),
            ..SystemAppearance::default()
        }
    }
}

pub fn watch(on_change: Box<dyn Fn(SystemAppearance) + Send>) -> bool {
    #[cfg(target_os = "linux")]
    {
        portal::watch(on_change)
    }
    #[cfg(not(target_os = "linux"))]
    {
        drop(on_change);
        false
    }
}

pub fn reread_on_focus() -> bool {
    !cfg!(target_os = "linux")
}

pub const APP_ID: &str = "io.github.coroom_share.coroom";

pub fn window_attributes(
    attributes: winit::window::WindowAttributes,
) -> winit::window::WindowAttributes {
    let attributes = attributes.with_window_icon(crate::icon::window_icon());
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::WindowAttributesExtWayland;
        use winit::platform::x11::WindowAttributesExtX11;
        let attributes = WindowAttributesExtWayland::with_name(attributes, APP_ID, "coroom");
        WindowAttributesExtX11::with_name(attributes, APP_ID, "coroom")
    }
    #[cfg(not(target_os = "linux"))]
    {
        attributes
    }
}

#[cfg(target_os = "linux")]
mod portal;

#[cfg(target_os = "windows")]
mod registry;

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn factor_from_kdeglobals(text: &str) -> Option<f32> {
    let mut in_kde = false;
    for line in text.lines().map(str::trim) {
        if let Some(group) = line.strip_prefix('[') {
            in_kde = group.strip_suffix(']') == Some("KDE");
        } else if in_kde
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "AnimationDurationFactor"
        {
            return value.trim().parse().ok();
        }
    }
    None
}

#[cfg(test)]
mod tests;

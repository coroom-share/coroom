use iced_core::border::{self, Border, Radius};
use iced_core::{Color, Shadow, Vector};

use crate::font::Fonts;
use crate::motion::Motion;
use crate::theme::{Accent, Mode, Palette, Tone, ToneColors};

mod button;
mod container;
mod icon;
mod menu;
mod shape;
mod slider;
mod text;
mod toggle;

pub use button::ButtonClass;
pub use container::ContainerClass;
pub use icon::{ProgressClass, SvgClass};
pub use shape::{image_radius, seat_radius, seat_ring_radius};
pub use slider::{OVERLAY_TRACK, SliderClass};
pub use text::{InputClass, TextClass};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub palette: Palette,
    pub fonts: Fonts,
    pub motion: Motion,
    pub blend: Option<Blend>,
    pub fade: Option<Fade>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blend {
    pub from: iced_widget::button::Status,
    pub progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fade {
    pub from: Tone,
    pub progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Surface {
    Window,
    Sidebar,
    #[default]
    Card,
    Dialog,
    Overlay,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(Mode::Light, Accent::Blue, Fonts::default())
    }
}

impl Theme {
    pub fn new(mode: Mode, accent: Accent, fonts: Fonts) -> Self {
        Self {
            palette: Palette::new(mode, accent),
            fonts,
            motion: Motion::FULL,
            blend: None,
            fade: None,
        }
    }

    pub fn tone(&self, tone: Tone) -> ToneColors {
        let to = self.palette.tone(tone);
        match self.fade {
            Some(fade) if fade.from != tone && fade.progress < 1.0 => {
                let from = self.palette.tone(fade.from);
                let t = fade.progress;
                ToneColors {
                    solid: from.solid.mix(to.solid, t),
                    text: from.text.mix(to.text, t),
                    soft: from.soft.mix(to.soft, t),
                    on_soft: from.on_soft.mix(to.on_soft, t),
                }
            }
            _ => to,
        }
    }

    pub fn mode(&self) -> Mode {
        self.palette.mode
    }

    pub fn text_color(&self) -> Color {
        self.palette.text.color()
    }

    pub fn background(&self) -> Color {
        self.palette.window.color()
    }

    pub fn surface(&self, surface: Surface) -> Color {
        let p = &self.palette;
        match surface {
            Surface::Window => p.window,
            Surface::Sidebar => p.sidebar,
            Surface::Card => p.card,
            Surface::Dialog => p.dialog,
            Surface::Overlay => p.overlay,
        }
        .color()
    }

    fn shadow(&self, blur: f32, y: f32, light: f32, dark: f32) -> Shadow {
        Shadow {
            color: self.palette.shadow.alpha(match self.palette.mode {
                Mode::Light => light,
                Mode::Dark => dark,
            }),
            offset: Vector::new(0.0, y),
            blur_radius: blur,
        }
    }
}

fn rounded(radius: f32) -> Radius {
    border::radius(radius)
}

fn outline(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: rounded(radius),
    }
}

pub fn mix(from: Color, to: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

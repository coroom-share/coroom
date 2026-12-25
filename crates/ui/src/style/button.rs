use iced_core::border::Border;
use iced_core::{Background, Color, Shadow, Vector};
use iced_widget::button;

use super::{Theme, mix};
use crate::sound::Cue;
use crate::theme::{Mode, Rgb};

mod framed;
mod surface;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ButtonClass {
    #[default]
    Normal,
    Primary,
    Flat,
    Link,
    Destructive,
    DestructiveFlat,
    DestructiveSoft,
    Nav {
        selected: bool,
    },
    Card,
    Overlay {
        active: bool,
    },
    OverlayChoice {
        selected: bool,
        rule: f32,
    },
    OverlayDisc,
    Swatch {
        color: Rgb,
        selected: bool,
    },
    Segment {
        selected: bool,
    },
    SegmentThumb,
    Choice {
        selected: bool,
    },
    ChoiceLit {
        lit: f32,
    },
}

impl ButtonClass {
    pub fn cue(self) -> Option<Cue> {
        match self {
            ButtonClass::Primary => Some(Cue::Confirm),
            ButtonClass::Segment { .. } | ButtonClass::SegmentThumb | ButtonClass::Nav { .. } => {
                None
            }
            _ => Some(Cue::Press),
        }
    }

    pub fn lifts(self) -> bool {
        matches!(
            self,
            ButtonClass::Normal
                | ButtonClass::Primary
                | ButtonClass::Destructive
                | ButtonClass::DestructiveSoft
        )
    }
}

impl button::Catalog for Theme {
    type Class<'a> = ButtonClass;

    fn default<'a>() -> Self::Class<'a> {
        ButtonClass::Normal
    }

    fn style(&self, class: &Self::Class<'_>, status: button::Status) -> button::Style {
        let to = self.button_style(*class, status);
        match self.blend {
            Some(blend) if blend.from != status && blend.progress < 1.0 => {
                mix_button(self.button_style(*class, blend.from), to, blend.progress)
            }
            _ => to,
        }
    }
}

impl Theme {
    pub(crate) fn button_style(&self, class: ButtonClass, status: button::Status) -> button::Style {
        let mut style = self.button_surface(class, status);
        if class.lifts() && status == button::Status::Hovered {
            style.shadow = match class {
                ButtonClass::Primary => Shadow {
                    color: self.palette.accent_bg.alpha(match self.palette.mode {
                        Mode::Light => 0.35,
                        Mode::Dark => 0.45,
                    }),
                    offset: Vector::new(0.0, 2.0),
                    blur_radius: 10.0,
                },
                _ => self.shadow(6.0, 2.0, 0.14, 0.4),
            };
        }
        style
    }
}

fn background_color(background: Option<Background>, fallback: Color) -> Option<Color> {
    match background {
        Some(Background::Color(color)) => Some(color),
        Some(Background::Gradient(_)) => None,
        None => Some(Color { a: 0.0, ..fallback }),
    }
}

fn mix_button(from: button::Style, to: button::Style, t: f32) -> button::Style {
    let background = match (from.background, to.background) {
        (None, None) => None,
        (a, b) => {
            let reference = background_color(b, Color::TRANSPARENT)
                .or_else(|| background_color(a, Color::TRANSPARENT))
                .unwrap_or(Color::TRANSPARENT);
            match (
                background_color(a, reference),
                background_color(b, reference),
            ) {
                (Some(a), Some(b)) => Some(Background::Color(mix(a, b, t))),
                _ => to.background,
            }
        }
    };
    let border_color = if from.border.width == 0.0 {
        Color {
            a: 0.0,
            ..to.border.color
        }
    } else {
        from.border.color
    };
    button::Style {
        background,
        text_color: mix(from.text_color, to.text_color, t),
        border: Border {
            color: mix(border_color, to.border.color, t),
            width: from.border.width + (to.border.width - from.border.width) * t,
            radius: to.border.radius,
        },
        shadow: Shadow {
            color: mix(from.shadow.color, to.shadow.color, t),
            offset: from.shadow.offset + (to.shadow.offset - from.shadow.offset) * t,
            blur_radius: from.shadow.blur_radius
                + (to.shadow.blur_radius - from.shadow.blur_radius) * t,
        },
        snap: to.snap,
    }
}

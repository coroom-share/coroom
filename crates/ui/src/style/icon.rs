use iced_core::{Background, Color};
use iced_widget::{progress_bar, rule, svg};

use super::{Theme, outline, rounded};
use crate::theme::{Tone, WHITE, graphic_on_all};
use crate::tokens::radius;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SvgClass {
    #[default]
    Text,
    Secondary,
    Accent,
    OnAccent,
    OnDestructive,
    Tone(Tone),
    Overlay,
    OverlaySecondary,
    OverlayTone(Tone),
    Disabled,
}

impl svg::Catalog for Theme {
    type Class<'a> = SvgClass;

    fn default<'a>() -> Self::Class<'a> {
        SvgClass::Text
    }

    fn style(&self, class: &Self::Class<'_>, _status: svg::Status) -> svg::Style {
        let p = &self.palette;
        let color = match *class {
            SvgClass::Text => p.text,
            SvgClass::Secondary => p.text_secondary,
            SvgClass::Accent => p.accent_text,
            SvgClass::OnAccent => p.on_accent,
            SvgClass::OnDestructive => p.on_destructive,
            SvgClass::Tone(tone) => self.tone(tone).text,
            SvgClass::Overlay => p.overlay_text,
            SvgClass::OverlaySecondary => p.overlay_text_secondary,
            SvgClass::OverlayTone(tone) => graphic_on_all(
                self.tone(tone).solid,
                &[
                    WHITE.mix(p.overlay, p.overlay_alpha),
                    p.window.mix(p.overlay, 0.96),
                ],
            ),
            SvgClass::Disabled => p.text_disabled,
        };
        svg::Style {
            color: Some(color.color()),
        }
    }
}

impl rule::Catalog for Theme {
    type Class<'a> = ();

    fn default<'a>() -> Self::Class<'a> {}

    fn style(&self, _class: &Self::Class<'_>) -> rule::Style {
        rule::Style {
            color: self.palette.border.color(),
            radius: rounded(0.0),
            fill_mode: rule::FillMode::Full,
            snap: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ProgressClass {
    #[default]
    Accent,
    Tone(Tone),
}

impl progress_bar::Catalog for Theme {
    type Class<'a> = ProgressClass;

    fn default<'a>() -> Self::Class<'a> {
        ProgressClass::Accent
    }

    fn style(&self, class: &Self::Class<'_>) -> progress_bar::Style {
        let p = &self.palette;
        let bar = match *class {
            ProgressClass::Accent => p.focus,
            ProgressClass::Tone(tone) => self.tone(tone).solid,
        };
        let planes: Vec<_> = [p.window, p.card, p.dialog]
            .into_iter()
            .chain(Tone::ALL.map(|tone| self.tone(tone).soft))
            .collect();
        let line = |color| graphic_on_all(color, &planes);
        progress_bar::Style {
            background: Background::Color(Color::TRANSPARENT),
            bar: Background::Color(line(bar).color()),
            border: outline(line(p.outline).color(), 1.0, radius::PILL),
        }
    }
}

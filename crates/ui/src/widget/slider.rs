use std::ops::RangeInclusive;

use iced_core::alignment::Horizontal;
use iced_core::{Alignment, Length};
use iced_widget::{Row, text};

use crate::font::UI;
use crate::icon::{Icon, icon_with};
use crate::style::{SliderClass, SvgClass, TextClass};
use crate::tokens::{size, space as gap, text as type_size};
use crate::{Element, Theme};

pub type Slider<'a, M> = iced_widget::Slider<'a, u8, M, Theme>;

const SLIDER_LABEL: f32 = 48.0;

pub fn switch<'a, M: Clone + 'a>(
    value: bool,
    on_toggle: Option<impl Fn(bool) -> M + 'a>,
) -> Element<'a, M> {
    crate::animate::Switch::new(value, on_toggle, 22.0).into()
}

#[allow(clippy::too_many_arguments)]
pub fn slider<'a, M: Clone + 'a>(
    range: RangeInclusive<u8>,
    value: u8,
    step: u8,
    default: u8,
    icon: Option<Icon>,
    label: impl text::IntoFragment<'a>,
    class: SliderClass,
    on_change: impl Fn(u8) -> M + 'a,
    on_release: Option<M>,
) -> Element<'a, M> {
    let icon_class = match class {
        SliderClass::Accent | SliderClass::AccentMuted => SvgClass::Secondary,
        SliderClass::Overlay | SliderClass::OverlayMuted => SvgClass::Overlay,
    };
    let leading = icon.map(|glyph| icon_with(glyph, size::ICON, icon_class));
    slider_with(
        range, value, step, default, leading, label, class, on_change, on_release,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn slider_with<'a, M: Clone + 'a>(
    range: RangeInclusive<u8>,
    value: u8,
    step: u8,
    default: u8,
    leading: Option<Element<'a, M>>,
    label: impl text::IntoFragment<'a>,
    class: SliderClass,
    on_change: impl Fn(u8) -> M + 'a,
    on_release: Option<M>,
) -> Element<'a, M> {
    let mut control: Slider<'a, M> = iced_widget::Slider::new(range, value, on_change)
        .step(step)
        .shift_step(1)
        .default(default)
        .height(size::CONTROL - 12.0)
        .class(class);
    if let Some(on_release) = on_release {
        control = control.on_release(on_release);
    }
    let text_class = match class {
        SliderClass::Accent | SliderClass::AccentMuted => TextClass::Secondary,
        SliderClass::Overlay | SliderClass::OverlayMuted => TextClass::OverlaySecondary,
    };
    let mut line = Row::new().spacing(gap::XS).align_y(Alignment::Center);
    if let Some(leading) = leading {
        line = line.push(leading);
    }
    line.push(control.width(Length::Fill))
        .push(
            text(label)
                .size(type_size::SECONDARY)
                .font(UI)
                .class(text_class)
                .width(Length::Fixed(SLIDER_LABEL))
                .align_x(Horizontal::Right),
        )
        .into()
}

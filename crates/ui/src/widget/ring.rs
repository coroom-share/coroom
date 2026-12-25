use std::sync::OnceLock;

use iced_core::Length;
use iced_widget::{stack, svg};

use crate::style::SvgClass;
use crate::{Element, Theme};

pub const RING: f32 = 40.0;

const STEPS: usize = 100;

const RADIUS: f32 = 18.0;

const TRACK_OPACITY: f32 = 0.2;

pub fn ring_step(value: f32) -> usize {
    (value.clamp(0.0, 1.0) * STEPS as f32).floor() as usize
}

pub fn ring_arc(step: usize) -> String {
    let center = RING / 2.0;
    let shape = if step >= STEPS {
        format!("<circle cx=\"{center}\" cy=\"{center}\" r=\"{RADIUS}\"/>")
    } else {
        let angle = std::f32::consts::TAU * step as f32 / STEPS as f32;
        let (x, y) = (center + RADIUS * angle.sin(), center - RADIUS * angle.cos());
        let large = u8::from(step * 2 > STEPS);
        let top = center - RADIUS;
        format!("<path d=\"M{center} {top}A{RADIUS} {RADIUS} 0 {large} 1 {x:.3} {y:.3}\"/>")
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {RING} {RING}\" fill=\"none\" \
         stroke=\"currentColor\" stroke-width=\"3\" stroke-linecap=\"round\">{shape}</svg>"
    )
}

fn arc(step: usize) -> svg::Handle {
    static ARCS: [OnceLock<svg::Handle>; STEPS + 1] = [const { OnceLock::new() }; STEPS + 1];
    ARCS[step.min(STEPS)]
        .get_or_init(|| svg::Handle::from_memory(ring_arc(step).into_bytes()))
        .clone()
}

pub fn ring<'a, M: 'a>(value: f32) -> Element<'a, M> {
    let circle = |step: usize, class: SvgClass, opacity: f32| {
        svg::Svg::<'a, Theme>::new(arc(step))
            .width(Length::Fixed(RING))
            .height(Length::Fixed(RING))
            .class(class)
            .opacity(opacity)
    };
    let step = ring_step(value);
    stack![
        circle(STEPS, SvgClass::Overlay, TRACK_OPACITY),
        circle(
            step.max(1),
            SvgClass::Accent,
            if step == 0 { 0.0 } else { 1.0 }
        ),
    ]
    .into()
}

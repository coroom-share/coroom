use iced_core::Length;
use iced_core::alignment::Horizontal;
use iced_core::text::Wrapping;
use iced_widget::{Space, container, space};

use super::Text;
use crate::Element;
use crate::slot::{OneLine, Reserve};

pub fn slot<'a, M: 'a>(content: Option<Element<'a, M>>) -> Element<'a, M> {
    content.unwrap_or_else(|| Space::new().into())
}

pub fn reserved<'a, M: 'a>(
    width: f32,
    height: f32,
    content: Option<Element<'a, M>>,
) -> Element<'a, M> {
    container(slot(content))
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .center_x(Length::Fixed(width))
        .center_y(Length::Fixed(height))
        .into()
}

pub fn reserve<'a, M: 'a>(
    samples: impl IntoIterator<Item = Element<'a, M>>,
    content: Option<Element<'a, M>>,
) -> Reserve<'a, M> {
    Reserve::new(samples, content)
}

pub fn steady<'a, M: 'a>(
    samples: impl IntoIterator<Item = Element<'a, M>>,
    content: impl Into<Element<'a, M>>,
) -> Reserve<'a, M> {
    reserve(samples, Some(content.into())).align_x(Horizontal::Center)
}

pub fn figure<'a, M: 'a>(
    style: impl Fn(String) -> Text<'a>,
    value: impl Into<String>,
    widest: &[&str],
) -> Element<'a, M> {
    figure_aligned(style, value, widest, Horizontal::Right)
}

pub fn figure_centered<'a, M: 'a>(
    style: impl Fn(String) -> Text<'a>,
    value: impl Into<String>,
    widest: &[&str],
) -> Element<'a, M> {
    figure_aligned(style, value, widest, Horizontal::Center)
}

pub fn figure_after<'a, M: 'a>(
    style: impl Fn(String) -> Text<'a>,
    value: impl Into<String>,
    widest: &[&str],
) -> Element<'a, M> {
    figure_aligned(style, value, widest, Horizontal::Left)
}

pub fn count<'a, M: 'a>(
    style: impl Fn(String) -> Text<'a> + Copy + 'a,
    value: f64,
    format: impl Fn(f64) -> String + 'a,
    widest: &[&str],
) -> Element<'a, M> {
    count_aligned(style, value, format, widest, Horizontal::Right)
}

pub fn count_after<'a, M: 'a>(
    style: impl Fn(String) -> Text<'a> + Copy + 'a,
    value: f64,
    format: impl Fn(f64) -> String + 'a,
    widest: &[&str],
) -> Element<'a, M> {
    count_aligned(style, value, format, widest, Horizontal::Left)
}

fn count_aligned<'a, M: 'a>(
    style: impl Fn(String) -> Text<'a> + Copy + 'a,
    value: f64,
    format: impl Fn(f64) -> String + 'a,
    widest: &[&str],
    align: Horizontal,
) -> Element<'a, M> {
    let widest: Vec<String> = widest.iter().map(|sample| (*sample).to_owned()).collect();
    crate::animate::Count::new(value, move |value| {
        let samples: Vec<&str> = widest.iter().map(String::as_str).collect();
        figure_aligned(style, format(value), &samples, align)
    })
    .into()
}

fn figure_aligned<'a, M: 'a>(
    style: impl Fn(String) -> Text<'a>,
    value: impl Into<String>,
    widest: &[&str],
    align: Horizontal,
) -> Element<'a, M> {
    let line =
        |content: String| -> Element<'a, M> { style(content).wrapping(Wrapping::None).into() };
    reserve(
        widest
            .iter()
            .flat_map(|sample| digit_variants(sample))
            .map(line),
        Some(line(value.into())),
    )
    .align_x(align)
    .into()
}

pub fn digit_variants(sample: &str) -> Vec<String> {
    if !sample.chars().any(|c| c.is_ascii_digit()) {
        return vec![sample.to_owned()];
    }
    ('0'..='9')
        .map(|digit| {
            sample
                .chars()
                .map(|c| if c.is_ascii_digit() { digit } else { c })
                .collect()
        })
        .collect()
}

pub fn one_line<'a, M: 'a>(
    full: impl Into<String>,
    style: impl Fn(String) -> Text<'a> + 'a,
) -> OneLine<'a, M> {
    OneLine::new(full, style)
}

pub fn gap<'a, M: 'a>(pixels: f32) -> Element<'a, M> {
    Space::new()
        .width(Length::Fixed(pixels))
        .height(Length::Fixed(pixels))
        .into()
}

pub fn fill<'a, M: 'a>() -> Element<'a, M> {
    space::horizontal().into()
}

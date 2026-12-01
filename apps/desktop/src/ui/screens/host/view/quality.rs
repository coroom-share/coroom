use super::*;
use iced_widget::{column, row};

pub(super) fn preset_lit(app: &App, preset: QualityPreset) -> f32 {
    let selected = app.settings.video.preset == preset;
    let Some((before, at)) = app.host.motion.preset else {
        return if selected { 1.0 } else { 0.0 };
    };
    let shown = progress(app, at, Token::Panel, Duration::ZERO);
    if selected {
        shown
    } else if before == preset {
        1.0 - shown
    } else {
        0.0
    }
}

pub(super) fn preset_card(app: &App, preset: QualityPreset, real: bool) -> Element<'_, Message> {
    let video = &app.settings.video;
    let selected = video.preset == preset;
    let mut values = video.clone();
    preset.apply(&mut values);
    let lead = if selected {
        icon_with(Icon::CircleCheck, 18.0, SvgClass::Accent)
    } else {
        icon_with(preset_icon(preset), 18.0, SvgClass::Accent)
    };
    let content = column![
        row![lead, ui::strong(preset_name(preset)).size(15.0)]
            .spacing(space::XS)
            .align_y(Alignment::Center),
        ui::secondary(preset_help(preset)).wrapping(Wrapping::WordOrGlyph),
        ui::caption(video_spec(&values)).wrapping(Wrapping::WordOrGlyph),
    ]
    .spacing(6)
    .width(Length::Fill);
    let message = if preset == QualityPreset::Custom {
        on(Msg::Advanced(true))
    } else {
        on(Msg::Preset(preset))
    };
    let lit = preset_lit(app, preset);
    let card = button(content)
        .padding(14)
        .width(Length::Fill)
        .height(if real { Length::Fill } else { Length::Shrink })
        .class(ButtonClass::ChoiceLit { lit })
        .on_press(message);
    Shift::new(card, Vector::new(0.0, -app.motion().slide(LIFT) * lit)).into()
}

pub(super) fn preset_cards(app: &App) -> Element<'_, Message> {
    let video = &app.settings.video;
    let mut presets = QualityPreset::PRESETS.to_vec();
    if video.preset == QualityPreset::Custom {
        presets.push(QualityPreset::Custom);
    }
    ui::equal_height_row(
        |real| {
            presets
                .iter()
                .map(|preset| preset_card(app, *preset, real))
                .collect()
        },
        space::S,
    )
}

pub(super) fn preset_segmented(app: &App) -> Element<'_, Message> {
    let video = &app.settings.video;
    let mut options: Vec<(String, Message, bool)> = QualityPreset::PRESETS
        .iter()
        .map(|preset| {
            (
                preset_short(*preset).to_owned(),
                on(Msg::Preset(*preset)),
                video.preset == *preset,
            )
        })
        .collect();
    if video.preset == QualityPreset::Custom {
        options.push((
            preset_short(QualityPreset::Custom).to_owned(),
            on(Msg::Advanced(true)),
            true,
        ));
    }
    ui::segmented(options)
}

pub(super) fn option_row<'a>(
    title: &'a str,
    subtitle: Option<String>,
    option: VideoOption,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    ui::pref_row(
        title,
        subtitle,
        row![tag(Video::when(option)), control]
            .spacing(space::S)
            .align_y(Alignment::Center),
    )
}

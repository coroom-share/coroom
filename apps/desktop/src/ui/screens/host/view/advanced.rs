use super::*;
use iced_widget::{column, row};

pub(super) fn advanced(app: &App) -> Element<'_, Message> {
    let state = &app.host;
    let video = &app.settings.video;
    let open = state.advanced;
    let status = if video.preset == QualityPreset::Custom {
        preset_name(QualityPreset::Custom).to_owned()
    } else {
        t!(
            "host-advanced-without-changes",
            perfil = preset_name(video.preset)
        )
    };
    let header = button(
        row![
            icon_with(
                if open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                size::ICON,
                SvgClass::Secondary
            ),
            column![
                ui::body(t!("host-advanced")),
                ui::secondary(if open {
                    t!("host-advanced-unfolded")
                } else {
                    t!("host-advanced-folded")
                })
                .wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(2)
            .width(Length::Fill),
            ui::caption(status),
        ]
        .spacing(space::S)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([10.0, 16.0]))
    .width(Length::Fill)
    .class(ButtonClass::Flat)
    .on_press(on(Msg::Advanced(!open)));
    let mut rows: Vec<Element<'_, Message>> = vec![header.into()];
    if open {
        rows.extend(advanced_options(app));
    }
    ui::boxed_list(rows)
}

pub(super) fn advanced_toggle(app: &App) -> Element<'_, Message> {
    let open = app.host.advanced;
    let control = ui::button_with(
        Kind::Flat,
        t!("host-advanced"),
        Some(if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        }),
        Some(on(Msg::Advanced(!open))),
    );
    ui::with_tooltip(
        control,
        if open {
            t!("host-advanced-unfolded")
        } else {
            t!("host-advanced-folded")
        },
    )
}

pub(super) fn advanced_options(app: &App) -> Vec<Element<'_, Message>> {
    let state = &app.host;
    let video = &app.settings.video;
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    let resolutions: Vec<Pick<Resolution>> = Resolution::ALL
        .iter()
        .rev()
        .map(|r| pick(*r, resolution_label(*r)))
        .collect();
    let resolution = resolutions
        .iter()
        .find(|c| c.value == video.max_resolution)
        .cloned();
    rows.push(option_row(
        t!("host-resolution-maximum"),
        Some(t!("host-resolution-help").to_owned()),
        VideoOption::Resolution,
        ui::select(resolutions, resolution, |c| on(Msg::Resolution(c))),
    ));
    let fps = ui::segmented(
        FPS_CHOICES
            .iter()
            .map(|fps| (fps.to_string(), on(Msg::Fps(*fps)), video.fps == *fps))
            .collect(),
    );
    rows.push(option_row(
        t!("host-frames-by-second"),
        None,
        VideoOption::Fps,
        fps,
    ));
    let codecs = codec_choices();
    let codec = codecs.iter().find(|c| c.value == video.codec).cloned();
    let codec_help = match state.room.as_ref().and_then(|room| room.codec.as_ref()) {
        Some(codec) => t!("host-codec-in-usage", codec = codec.as_str()),
        None => t!("host-codec-help").to_owned(),
    };
    rows.push(option_row(
        t!("host-codec"),
        Some(codec_help),
        VideoOption::Codec,
        ui::select(codecs, codec, |c| on(Msg::Codec(c))),
    ));
    let encoders = encoder_choices();
    let encoder = encoders.iter().find(|c| c.value == video.encoder).cloned();
    rows.push(option_row(
        t!("host-encoder"),
        Some(t!("host-encoder-help").to_owned()),
        VideoOption::Codec,
        ui::select(encoders, encoder, |c| on(Msg::Encoder(c))),
    ));
    rows.push(option_row(
        t!("host-chroma"),
        Some(chroma_hint(app)),
        VideoOption::Chroma444,
        ui::switch(video.chroma_444, Some(|on_off| on(Msg::Chroma444(on_off)))),
    ));
    rows.push(option_row(
        "HDR",
        Some(hdr_hint(app)),
        VideoOption::Hdr,
        ui::switch(video.hdr, Some(|on_off| on(Msg::Hdr(on_off)))),
    ));
    if state.room.is_none() {
        let test = state.mode == ShareMode::Test;
        rows.push(ui::pref_row(
            t!("host-use-font-test"),
            Some(t!("host-font-test-row").to_owned()),
            ui::switch(
                test,
                Some(|on_off| {
                    on(Msg::Mode(if on_off {
                        ShareMode::Test
                    } else {
                        ShareMode::Screen
                    }))
                }),
            ),
        ));
    }
    rows
}

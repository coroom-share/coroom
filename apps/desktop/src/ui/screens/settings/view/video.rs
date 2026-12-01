use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) fn codec_dependent(
    app: &App,
    hint: fn(Option<&VideoSupport>, Option<Codec>) -> String,
) -> Element<'_, Message> {
    let support = app.video_support.as_ref();
    let variants = [
        CodecChoice::Auto,
        CodecChoice::Av1,
        CodecChoice::Hevc,
        CodecChoice::H264,
    ]
    .map(|choice| hint(support, codec_of(choice)))
    .to_vec();
    varying(
        variants,
        help(hint(support, codec_of(app.settings.video.codec))),
    )
}

pub(in crate::ui::screens::settings) fn video(app: &App) -> Element<'_, Message> {
    let video = &app.settings.video;
    let host_msg = Message::Host;
    let presets = ui::segmented(
        QualityPreset::PRESETS
            .into_iter()
            .chain([QualityPreset::Custom])
            .map(|preset| {
                (
                    preset_short(preset).to_owned(),
                    host_msg(host::Msg::Preset(preset)),
                    video.preset == preset,
                )
            })
            .collect(),
    );
    let preset_variants = QualityPreset::PRESETS
        .into_iter()
        .chain([QualityPreset::Custom])
        .map(|preset| {
            t!(
                "settings-profile",
                name = preset_name(preset),
                help = preset_help(preset)
            )
        })
        .collect();
    let quality = setting(
        t!("settings-quality-by-default"),
        Some(
            column![
                varying(
                    preset_variants,
                    help(t!(
                        "settings-profile",
                        name = preset_name(video.preset),
                        help = preset_help(video.preset)
                    )),
                ),
                presets
            ]
            .spacing(space::S)
            .into(),
        ),
        None,
        ui::gap(0.0),
    );
    let resolutions: Vec<host::Pick<Resolution>> = Resolution::ALL
        .iter()
        .rev()
        .map(|r| pick(*r, resolution_label(*r)))
        .collect();
    let resolution = resolutions
        .iter()
        .find(|c| c.value == video.max_resolution)
        .cloned();
    let fps = ui::segmented(
        FPS_CHOICES
            .iter()
            .map(|fps| {
                (
                    fps.to_string(),
                    host_msg(host::Msg::Fps(*fps)),
                    video.fps == *fps,
                )
            })
            .collect(),
    );
    let codecs = codec_choices();
    let codec = codecs.iter().find(|c| c.value == video.codec).cloned();
    let encoders = encoder_choices();
    let encoder = encoders.iter().find(|c| c.value == video.encoder).cloned();
    let advanced = vec![
        setting(
            t!("host-resolution-maximum"),
            Some(help(t!("host-resolution-help"))),
            Some(Applies::of_video(VideoOption::Resolution)),
            ui::select(resolutions, resolution, move |c| {
                host_msg(host::Msg::Resolution(c))
            }),
        ),
        setting(
            t!("host-frames-by-second"),
            None,
            Some(Applies::of_video(VideoOption::Fps)),
            fps,
        ),
        setting(
            t!("host-codec"),
            Some(help(t!("host-codec-help"))),
            Some(Applies::of_video(VideoOption::Codec)),
            ui::select(codecs, codec, move |c| host_msg(host::Msg::Codec(c))),
        ),
        setting(
            t!("host-encoder"),
            Some(help(t!("host-encoder-help"))),
            Some(Applies::of_video(VideoOption::Codec)),
            ui::select(encoders, encoder, move |c| host_msg(host::Msg::Encoder(c))),
        ),
        setting(
            t!("host-chroma"),
            Some(codec_dependent(app, chroma_hint)),
            Some(Applies::of_video(VideoOption::Chroma444)),
            ui::switch(
                video.chroma_444,
                Some(move |on_off| host_msg(host::Msg::Chroma444(on_off))),
            ),
        ),
        setting(
            "HDR",
            Some(codec_dependent(app, hdr_hint)),
            Some(Applies::of_video(VideoOption::Hdr)),
            ui::switch(
                video.hdr,
                Some(move |on_off| host_msg(host::Msg::Hdr(on_off))),
            ),
        ),
    ];
    let screen = vec![
        setting(
            t!("room-scaling"),
            Some(help(t!("room-scaling-note"))),
            None,
            ui::secondary(t!("room-adjust")),
        ),
        setting(
            t!("room-vsync"),
            Some(help(t!("room-vsync-note"))),
            Some(Applies::Now),
            ui::switch(video.vsync, Some(|on_off| on(Msg::Vsync(on_off)))),
        ),
        setting(
            t!("room-decode-by-software"),
            Some(help(t!("room-decode-note"))),
            Some(Applies::Now),
            ui::switch(
                video.decoder == DecoderChoice::Software,
                Some(|on_off| on(Msg::SoftwareDecoder(on_off))),
            ),
        ),
    ];
    groups(vec![
        ui::section(
            t!("host-quality"),
            Some(t!("settings-quality-help").to_owned()),
            vec![quality],
        ),
        ui::section(
            t!("host-advanced"),
            Some(t!("host-advanced-unfolded").to_owned()),
            advanced,
        ),
        ui::section(
            t!("settings-in-your-screen"),
            Some(t!("settings-in-your-screen-help").to_owned()),
            screen,
        ),
    ])
}

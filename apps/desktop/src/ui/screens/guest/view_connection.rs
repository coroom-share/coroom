use super::*;
use iced_widget::column;

pub(super) fn connection_tab<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let dark = dark(app);
    let summary = state.stats.as_ref().map(|stats| &stats.summary);
    let mut sections = Column::new()
        .spacing(space::M + space::XXS)
        .padding(Padding::from([space::S, space::M]));
    let note = |content: String| -> Element<'a, Message> {
        overlay_text(content)
            .size(type_size::CAPTION)
            .wrapping(Wrapping::WordOrGlyph)
            .into()
    };

    let headline: Element<'a, Message> = match (state.rtt_ms(), state.level()) {
        (Some(rtt), Some(level)) => row![
            ui::with_tooltip(
                ui::figure_after(
                    |content: String| {
                        text(content)
                            .size(type_size::TITLE)
                            .font(coroom_ui::font::SEMIBOLD)
                            .class(TextClass::Overlay)
                    },
                    stats::latency(rtt).0,
                    &[stats::LATENCY_WIDEST],
                ),
                t!("room-latency-tip-short"),
            ),
            ui::fill(),
            level_badge(level),
        ]
        .align_y(Alignment::Center)
        .into(),
        _ => overlay_text(t!("room-measuring")).into(),
    };
    let mut link_rows = vec![headline];
    if let Some(path) = state.path {
        let (label, tone, meaning) = match path {
            Path::Direct => (
                route_label(path).to_owned(),
                Tone::Success,
                t!("room-direct-between-two-computers").to_owned(),
            ),
            Path::Relayed => (
                match &state.relay_reason {
                    Some(reason) => {
                        format!("{} · {}", route_label(path), short_relay_reason(reason))
                    }
                    None => route_label(path).to_owned(),
                },
                Tone::Warning,
                t!("room-relay-in-plain").to_owned(),
            ),
        };
        link_rows.push(
            row![
                overlay_text(t!("room-path")).width(Length::Fill),
                ui::dot(tone),
                text(label)
                    .size(type_size::SECONDARY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Custom(dark.tone(tone).text.color()))
                    .wrapping(Wrapping::None)
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into(),
        );
        link_rows.push(note(meaning));
        if path == Path::Relayed
            && let Some(reason) = &state.relay_reason
        {
            link_rows.push(note(capitalize(reason)));
        }
    }
    if let Some(link) = summary.and_then(|summary| summary.link.as_ref()) {
        link_rows.push(stat_row(
            t!("room-loss"),
            stats::percent(link.loss_percent),
            &stats::PERCENT_WIDEST,
        ));
    }
    sections = sections.push(stat_section(t!("room-latency-with-host"), link_rows));

    if let Some(summary) = summary {
        let mut rows = vec![
            stat_row(
                t!("room-frames-by-second"),
                stats::number(summary.fps_recent, 0),
                &["888"],
            ),
            stat_row(
                t!("room-bitrate"),
                stats::kbps(summary.bitrate_recent_kbps),
                &stats::KBPS_WIDEST,
            ),
        ];
        let target = summary
            .link
            .as_ref()
            .map(|link| link.target_kbps)
            .filter(|kbps| *kbps > 0);
        if let Some(kbps) = target {
            rows.push(stat_row(
                t!("room-target-host"),
                stats::kbps(f64::from(kbps)),
                &stats::KBPS_WIDEST,
            ));
        }
        rows.push(note(t!("room-quality-choose-host").to_owned()));
        sections = sections.push(stat_section(t!("room-video"), rows));
    }

    let input = summary.and_then(|summary| summary.input).map_or_else(
        || t!("room-measuring").to_owned(),
        |l| median(l.samples, l.p50_us),
    );
    let video = summary.map_or_else(
        || t!("room-measuring").to_owned(),
        |summary| median(summary.total.samples, summary.total.p50_us),
    );
    let audio = summary
        .and_then(|summary| summary.audio.as_ref())
        .and_then(|audio| audio.track(AudioTrack::Game))
        .filter(|track| track.total.samples > 0)
        .map_or_else(
            || "—".to_owned(),
            |track| median(track.total.samples, track.total.p50_us),
        );
    sections = sections.push(stat_section(
        t!("room-latency-added"),
        vec![
            stat_row(t!("room-entry-mouse-game"), input, &["888 ms"]),
            stat_row(t!("room-video-capture-screen"), video, &["888 ms"]),
            stat_row(t!("room-audio"), audio, &["888 ms"]),
        ],
    ));

    if let (Some(name), Some(number)) = (&state.host_name, &state.safety_number) {
        let compare = button(
            text(t!("room-compare"))
                .size(type_size::CAPTION)
                .font(coroom_ui::font::SEMIBOLD)
                .class(TextClass::Custom(dark.accent_text.color())),
        )
        .padding(Padding::from([2.0, 6.0]))
        .class(ButtonClass::Overlay { active: false })
        .on_press(on(Msg::Safety));
        sections = sections.push(
            column![
                panel_heading(
                    &t!("room-check-number", name = name.as_str()),
                    Some(compare.into())
                ),
                safety_block(number),
                note(t!("room-safety-number-help", name = name.as_str())),
            ]
            .spacing(6),
        );
    }
    sections = sections.push(
        row![
            overlay_text(t!("room-more-detail-in")).size(type_size::CAPTION),
            button(
                text(t!("room-diagnostics"))
                    .size(type_size::CAPTION)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Custom(dark.accent_text.color()))
            )
            .padding(Padding::from([2.0, 4.0]))
            .class(ButtonClass::Overlay { active: false })
            .on_press(Message::Diagnostics(diagnostics::Msg::Open)),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    );

    scrollable(sections).height(Length::Fill).into()
}

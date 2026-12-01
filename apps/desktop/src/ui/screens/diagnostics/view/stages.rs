use super::*;
use iced_widget::column;

pub(super) const STAGE_BAR: f32 = 8.0;

pub(super) const STAGE_NAME: f32 = 168.0;

pub(super) fn stages_card<'a>(app: &App, summary: Option<&LatencySummary>) -> Element<'a, Message> {
    let percentile = app.diagnostics.percentile;
    let toggle = ui::segmented(
        [Percentile::P50, Percentile::P95]
            .into_iter()
            .map(|option| {
                (
                    option.label().to_owned(),
                    Message::Diagnostics(Msg::Percentile(option)),
                    option == percentile,
                )
            })
            .collect(),
    );
    let values = summary.and_then(|summary| groups(summary, percentile).map(|v| (summary, v)));
    let detail = summary.map(|summary| {
        t!(
            "diagnostics-stages-detail",
            percentile = percentile.label(),
            frames = summary.frames_in_window
        )
    });
    let header = row![
        container(section_title(t!("diagnostics-stages-title"), detail)).width(Length::Fill),
        toggle
    ]
    .spacing(gap::S)
    .align_y(Alignment::Center);
    let Some((summary, values)) = values else {
        return section(
            header.into(),
            ui::card(
                column![ui::secondary(t!("diagnostics-stages-empty")), ui_draws(app)]
                    .spacing(gap::XS),
            ),
        )
        .into();
    };
    let largest = values.iter().copied().max().unwrap_or(0).max(1);
    let mut rows: Vec<Element<'a, Message>> = values
        .iter()
        .enumerate()
        .map(|(index, us)| {
            let filled = (*us * 1000 / largest) as u16;
            let mut bar = Row::new().width(Length::Fill);
            if filled > 0 {
                bar = bar.push(
                    container(Space::new())
                        .width(Length::FillPortion(filled))
                        .height(Length::Fixed(STAGE_BAR))
                        .class(ContainerClass::BarSegment { alternate: false }),
                );
            }
            if filled < 1000 {
                bar = bar.push(Space::new().width(Length::FillPortion(1000 - filled)));
            }
            container(
                row![
                    container(ui::body(group_label(index)).wrapping(Wrapping::WordOrGlyph))
                        .width(Length::Fixed(STAGE_NAME)),
                    bar,
                    ui::figure(ui::strong, ms_us(*us), &stats::MS_WIDEST),
                ]
                .spacing(gap::M)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([8.0, 16.0]))
            .width(Length::Fill)
            .into()
        })
        .collect();
    let (video, input, added) = totals(summary, percentile);
    let hint = ui::secondary(t!(
        "diagnostics-stages-summary",
        video = video,
        input = input,
        added = added
    ))
    .wrapping(Wrapping::WordOrGlyph);
    rows.push(
        container(column![hint, ui_draws(app)].spacing(gap::XXS))
            .padding(Padding::from([10.0, 16.0]))
            .width(Length::Fill)
            .into(),
    );
    section(header.into(), ui::boxed_list(rows)).into()
}

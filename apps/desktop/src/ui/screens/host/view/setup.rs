use super::*;
use iced_widget::{column, row};

pub(super) fn setup_summary(app: &App) -> String {
    let state = &app.host;
    let what = sharing_label(&state.sharing());
    if state.mode == ShareMode::Nothing {
        what
    } else {
        format!("{what} · {}", preset_name(app.settings.video.preset))
    }
}

pub(super) fn setup(app: &App) -> Element<'_, Message> {
    let state = &app.host;
    let top = ui::equal_height_row(
        |real| {
            vec![
                container(source_card(app, real))
                    .width(Length::FillPortion(23))
                    .height(if real { Length::Fill } else { Length::Shrink })
                    .into(),
                container(invite_card(app, real))
                    .width(Length::FillPortion(20))
                    .height(if real { Length::Fill } else { Length::Shrink })
                    .into(),
            ]
        },
        space::M,
    );
    let mut quality_body = column![preset_cards(app)].spacing(space::XS);
    if state.advanced {
        quality_body = quality_body.push(ui::boxed_list(advanced_options(app)));
    }
    let quality = group(
        group_head(
            t!("host-quality"),
            Some(t!("host-quality-help")),
            Some(advanced_toggle(app)),
        ),
        quality_body,
    );
    let audio = group(
        group_head(t!("host-audio-and-voice"), None, None),
        ui::boxed_list(audio_rows(app, true)),
    );
    let page = column![top, quality, audio].spacing(space::M);
    let error = state.error.as_ref().map(|error| {
        container(ui::banner(
            Tone::Error,
            t!("host-could-not-open-room", error = error),
            Some((t!("host-retry"), on(Msg::Start))),
        ))
        .padding(Padding {
            bottom: space::S,
            ..Padding::ZERO
        })
        .into()
    });
    let marked = marked_count(app);
    let note = match marked {
        0 => t!("host-code-appears").to_owned(),
        1 => t!("host-you-will-invite-a-one").to_owned(),
        n => t!("host-you-will-invite-a-n", n = n),
    };
    let summary = column![
        ui::one_line(setup_summary(app), ui::strong).width(Length::Fill),
        ui::one_line(note, ui::secondary).width(Length::Fill),
    ]
    .spacing(2)
    .width(Length::Fill);
    let action: Element<'_, Message> = if state.starting {
        let since = state.starting_since.unwrap_or(app.now);
        let label = if coroom_session::codec::Capabilities::is_probed() {
            t!("host-opening-room")
        } else {
            t!("host-checking-codecs")
        };
        container(ui::progress(
            label,
            None,
            app.now.duration_since(since).as_secs_f32() / 1.4,
        ))
        .width(Length::Fixed(420.0))
        .into()
    } else {
        ui::button_with(
            Kind::Primary,
            if marked > 0 {
                t!("host-open-room-and-invite")
            } else {
                t!("host-open-room")
            },
            Some(Icon::ShareScreen),
            (!state.picking).then(|| on(Msg::Start)),
        )
        .into()
    };
    let bar = container(
        container(column![
            ui::slot(error),
            row![summary, action]
                .spacing(space::M)
                .align_y(Alignment::Center)
        ])
        .max_width(size::CONTENT),
    )
    .padding(Padding::from([space::XS, space::XL]))
    .center_x(Length::Fill)
    .class(ContainerClass::Headerbar);
    column![
        container(ui::page("share", page)).height(Length::Fill),
        rule::horizontal(1),
        bar
    ]
    .into()
}

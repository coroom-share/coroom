use super::*;
use iced_widget::column;

mod join;
mod online;
mod rooms;
mod share;
mod tray;

pub(crate) use join::*;
use online::*;
pub(crate) use rooms::*;
pub(crate) use share::*;
#[cfg(test)]
pub(crate) use tray::busy_reason;
use tray::*;

pub fn view<'a>(app: &'a App) -> Element<'a, Message> {
    let (blocking, notices) = notices(app);
    let below = |content: Element<'a, Message>, top: f32| -> Element<'a, Message> {
        container(content)
            .padding(Padding {
                top,
                ..Padding::ZERO
            })
            .into()
    };
    let blocking = blocking.map(|notice| {
        container(notice)
            .padding(Padding {
                bottom: space::M,
                ..Padding::ZERO
            })
            .into()
    });
    let notices = (!notices.is_empty()).then(|| {
        below(
            Column::with_children(notices).spacing(space::XS).into(),
            SECTION_GAP,
        )
    });
    let hero: Element<'a, Message> = if content_width(app) >= HERO_ROW_FROM {
        let portion = |block: Element<'a, Message>, portion: u16, real: bool| {
            container(block)
                .width(Length::FillPortion(portion))
                .height(block_height(real))
                .into()
        };
        ui::equal_height_row(
            |real| {
                vec![
                    portion(share_block(app, real, block_height(real)), 3, real),
                    portion(join_ticket(app, real, block_height(real), false), 2, real),
                ]
            },
            space::M,
        )
    } else {
        column![
            share_block(app, true, Length::Shrink),
            join_ticket(app, true, Length::Shrink, true)
        ]
        .spacing(space::M)
        .into()
    };
    let page = column![
        ui::slot(blocking),
        hero,
        below(tray(app), SECTION_GAP),
        below(online_now(app), SECTION_GAP),
        ui::slot(notices),
    ];
    ui::page("home", page)
}

pub(super) fn content_width(app: &App) -> f32 {
    let rail = if ui::rail_is_wide(app.window.width) {
        ui::RAIL_WIDE
    } else {
        ui::RAIL_NARROW
    };
    (app.window.width - rail - 1.0 - 2.0 * space::XL).min(size::CONTENT)
}

pub(super) fn notices(app: &App) -> (Option<Element<'_, Message>>, Vec<Element<'_, Message>>) {
    let mut out = Vec::new();
    let mut client_older = false;
    let mut blocking = None;
    if let Some((_, gap)) = &app.update.protocol {
        blocking = Some(crate::ui::screens::updates::protocol_banner(
            app,
            *gap,
            Kind::Normal,
        ));
        client_older = matches!(gap, crate::update::ProtocolGap::ClientOlder { .. });
    } else if server_down(app) {
        blocking = Some(ui::banner(
            Tone::Error,
            t!("home-offline-reason"),
            Some((
                t!("app-open-diagnostics"),
                Message::Diagnostics(crate::ui::screens::diagnostics::Msg::Open),
            )),
        ));
    }
    let redundant = client_older
        && matches!(
            app.update.updater.home_notice(),
            crate::update::HomeNotice::Available | crate::update::HomeNotice::Ready { .. }
        );
    if !redundant {
        out.extend(crate::ui::screens::updates::home_banner(app));
    }
    if let Some(usage) = &app.usage {
        if !usage.relay_enabled {
            out.push(ui::banner(Tone::Warning, t!("home-relay-disabled"), None));
        } else if let Some(quota) = usage.quota_bytes.filter(|quota| *quota > 0) {
            let used = usage.bytes as f64 / quota as f64;
            if used >= 0.8 {
                out.push(ui::banner(
                    if used >= 1.0 {
                        Tone::Error
                    } else {
                        Tone::Warning
                    },
                    t!(
                        "home-relay-usage",
                        percent = format!("{:.0}", (used * 100.0).min(100.0)),
                        used = crate::ui::stats::bytes(usage.bytes),
                        quota = crate::ui::stats::bytes(quota)
                    ),
                    None,
                ));
            }
        }
    }
    (blocking, out)
}

pub(super) fn block_header<'a>(
    title: impl iced_core::text::IntoFragment<'a>,
    explanation: &'a str,
) -> Column<'a, Message, coroom_ui::Theme, coroom_ui::Renderer> {
    column![
        ui::heading(title).wrapping(Wrapping::WordOrGlyph),
        ui::secondary(explanation).wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(2)
    .width(Length::Fill)
}

pub(super) fn reason<'a>(why: impl iced_core::text::IntoFragment<'a>) -> Element<'a, Message> {
    row![
        icon_with(Icon::Info, 14.0, SvgClass::Tone(Tone::Info)),
        ui::caption(why).wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(6)
    .align_y(Alignment::Start)
    .into()
}

pub(super) fn block_height(real: bool) -> Length {
    if real { Length::Fill } else { Length::Shrink }
}

pub(super) fn block_filler<'a>(height: Length) -> Element<'a, Message> {
    ui::slot((height == Length::Fill).then(|| Space::new().height(Length::Fill).into()))
}

pub(super) fn spaced<'a>(
    content: impl Into<Element<'a, Message>>,
    top: f32,
) -> Element<'a, Message> {
    container(content)
        .padding(Padding {
            top,
            ..Padding::ZERO
        })
        .width(Length::Fill)
        .into()
}

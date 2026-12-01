use super::*;
use iced_widget::column;

pub(super) fn host_body<'a>(app: &'a App) -> Vec<Element<'a, Message>> {
    let host = &app.diagnostics.host;
    let total = host.statuses.len();
    let relayed = host
        .statuses
        .iter()
        .filter(|status| status.path == Some(Path::Relayed))
        .count();
    let banner = if total == 0 {
        route_banner(
            Tone::Info,
            t!("diagnostics-host-empty-title").to_owned(),
            t!("diagnostics-host-empty-text").to_owned(),
            false,
        )
    } else if relayed > 0 {
        route_banner(
            Tone::Warning,
            t!(
                "diagnostics-host-relay-title",
                relayed = relayed,
                total = total,
                host = server_host(app)
            ),
            t!("diagnostics-host-relay-text").to_owned(),
            false,
        )
    } else {
        route_banner(
            Tone::Success,
            t!("diagnostics-host-direct-title").to_owned(),
            t!("diagnostics-host-direct-text").to_owned(),
            false,
        )
    };
    let mut body = vec![banner];
    if let Some(mapping) = &host.mapping {
        body.push(
            section(
                section_title(t!("diagnostics-your-router"), None),
                ui::boxed_list(vec![line_view(router_line(mapping))]),
            )
            .into(),
        );
    }
    for status in &host.statuses {
        let route = host.routes.get(&status.guest);
        let empty = Route::default();
        let detail = tried_detail(app, route.unwrap_or(&empty));
        let lamp = match status.path {
            Some(Path::Direct) => Tone::Success,
            Some(Path::Relayed) | None => Tone::Warning,
        };
        let heading = row![
            seat_lamp(
                &app.theme,
                &status.name,
                crate::ui::avatars::of(app, status.avatar),
                GUEST_SEAT,
                Some(lamp),
                Surface::Dialog,
            ),
            ui::one_line(status.name.clone(), ui::heading).width(Length::Fill),
            path_badge(status.path, status.rtt_ms),
        ]
        .spacing(gap::S)
        .align_y(Alignment::Center);
        let mut block = column![rule::horizontal(1), heading].spacing(gap::S);
        if status.path == Some(Path::Relayed)
            && let Some(reason) = route.and_then(relay_why)
        {
            block = block.push(
                ui::secondary(t!("diagnostics-relay-reason", reason = reason))
                    .wrapping(Wrapping::WordOrGlyph),
            );
        }
        let tried = route.is_some_and(|route| !route.candidates.is_empty())
            || !status.candidates.is_empty();
        block = block.push(route_columns(
            detail,
            tried,
            host_guest_lines(app, status, route),
            host_guest_metrics(status, route),
        ));
        body.push(block.into());
    }
    if total > 0 {
        body.push(
            ui::secondary(t!("diagnostics-stages-host"))
                .wrapping(Wrapping::WordOrGlyph)
                .into(),
        );
    }
    body.push(equipment(app));
    body
}

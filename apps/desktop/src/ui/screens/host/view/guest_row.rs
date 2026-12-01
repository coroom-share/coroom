use super::*;
use iced_widget::{column, row};

pub(super) fn guest_row<'a>(
    app: &'a App,
    room: &'a Room,
    status: &'a GuestStatus,
) -> Element<'a, Message> {
    use coroom_transport::Path;
    let id = status.guest;
    let permissions = status.permissions;
    let mut facts = Vec::new();
    match status.path {
        Some(Path::Direct) => facts.push(t!("host-direct").to_owned()),
        Some(Path::Relayed) => {
            facts.push(t!("host-relay").to_owned());
            if let Some(reason) = relay_reason(status) {
                facts.push(reason.to_owned());
            }
        }
        None => facts.push(t!("host-connecting").to_owned()),
    }
    let input = permissions.keyboard_mouse || permissions.gamepad_slot.is_some();
    let sharing = app
        .host
        .shared
        .as_ref()
        .is_some_and(|shared| shared.mode != ShareMode::Nothing);
    if status.video_paused && input {
        facts.push(t!("host-entry-in-pause").to_owned());
    } else if input && !sharing {
        facts.push(t!("host-their-controller-in-pause").to_owned());
    }
    if status.gamepad_problem.is_some() {
        facts.push(t!("host-their-controller-not-works").to_owned());
    }
    facts.push(crate::ui::grants::permissions(&permissions));
    if !status.input_key && input {
        facts.push(t!("host-waiting-key").to_owned());
    }
    let talking = room.voice.talkers.contains(&id.0);
    let narrow = compact(app);
    let watching = sharing && status.path.is_some();
    let first: Element<'a, Message> = if narrow {
        row![
            ui::one_line(status.name.clone(), ui::strong).width(Length::Fill),
            state_slot(talking, status.video_paused, watching),
            latency_badge(status.rtt_ms, true),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .into()
    } else {
        let mut tags = Vec::new();
        tags.extend(video_tag(status.video_paused, watching));
        if talking {
            tags.push(speaking_tag());
        }
        name_line(status.name.clone(), tags)
    };
    let mut header = row![
        coroom_ui::avatar::ringed_lamp(
            &app.theme,
            &status.name,
            avatars::of(app, status.avatar),
            size::AVATAR,
            talking,
            Some(link_lamp(status)),
            Surface::Card,
        ),
        column![first, facts_line(facts.join(" · "), narrow)]
            .spacing(2)
            .width(Length::Fill),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    if !narrow {
        header = header.push(trailing(latency_badge(status.rtt_ms, true), narrow));
    }
    let header = header.push(chevron(app, Person::Guest(id), &status.name));
    person_row(
        app,
        Person::Guest(id),
        header.into(),
        guest_details(app, room, status),
    )
}

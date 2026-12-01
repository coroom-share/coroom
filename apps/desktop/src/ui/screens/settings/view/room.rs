use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) fn room(app: &App) -> Element<'_, Message> {
    let room = &app.settings.room;
    let mut as_host = vec![setting(
        t!("settings-guests-join-muted"),
        Some(help(t!("settings-guests-join-muted-help"))),
        Some(Applies::NextRoom),
        ui::switch(
            room.guests_muted,
            Some(|on_off| on(Msg::GuestsMuted(on_off))),
        ),
    )];
    if REMEMBERS_SHARE_PERMISSION {
        as_host.push(share_permission_row(app));
    }
    groups(vec![
        ui::section(t!("settings-as-host"), None, as_host),
        ui::section(
            t!("settings-as-guest"),
            None,
            vec![setting(
                t!("settings-who-speaks"),
                Some(help(t!("settings-who-speaks-help"))),
                Some(Applies::Now),
                ui::switch(
                    room.talking_overlay,
                    Some(|on_off| on(Msg::TalkingOverlay(on_off))),
                ),
            )],
        ),
    ])
}

pub(in crate::ui::screens::settings) fn share_permission_row(app: &App) -> Element<'_, Message> {
    let tokens = &app.host.restore_tokens;
    let screen = tokens.get(ShareKind::Screen).is_some();
    let window = tokens.get(ShareKind::App).is_some();
    let current = match (screen, window) {
        (true, true) => t!("settings-permission-remembered-screen-and-window"),
        (true, false) => t!("settings-permission-remembered-screen"),
        (false, true) => t!("settings-permission-remembered-window"),
        (false, false) => t!("settings-permission-without-remember"),
    };
    let variants = [
        t!("settings-permission-remembered-screen-and-window"),
        t!("settings-permission-remembered-screen"),
        t!("settings-permission-remembered-window"),
        t!("settings-permission-without-remember"),
    ]
    .map(str::to_owned)
    .to_vec();
    let below = column![
        varying(variants, help(current)),
        note(t!("settings-permission-screen-help")),
    ]
    .spacing(2);
    setting(
        t!("settings-permission-screen"),
        Some(below.into()),
        None,
        ui::button_with(
            Kind::DestructiveSoft,
            t!("settings-forget-permission-screen"),
            None,
            (!tokens.is_empty()).then(|| on(Msg::ForgetSharePermission)),
        ),
    )
}

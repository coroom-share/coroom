use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) fn notifications<'a>(app: &'a App) -> Element<'a, Message> {
    let notifications = &app.settings.notifications;
    let room = &app.settings.room;
    let volume = notifications.volume;
    let volume_row = setting(
        t!("settings-volume-notices"),
        Some(help(t!("settings-volume-notices-help"))),
        None,
        container(ui::slider(
            0..=100,
            volume,
            5,
            DEFAULT_NOTIFICATION_VOLUME,
            Some(if volume == 0 {
                Icon::VolumeOff
            } else {
                Icon::Volume
            }),
            t!("settings-percent", percent = volume),
            if volume == 0 {
                SliderClass::AccentMuted
            } else {
                SliderClass::Accent
            },
            |percent| on(Msg::NotificationVolume(percent)),
            Some(on(Msg::NotificationVolumeDone)),
        ))
        .width(Length::Fixed(TONE_SELECT_WIDTH + 110.0)),
    );
    let rows = |events: &[SoundEvent]| -> Vec<Element<'a, Message>> {
        events.iter().map(|event| sound_row(app, *event)).collect()
    };
    let files = if cfg!(target_os = "windows") {
        t!("settings-tone-help-windows")
    } else {
        t!("settings-tone-help-linux")
    };
    let mut chat = rows(&[SoundEvent::ChatMessage]);
    chat.extend([
        setting(
            t!("settings-notification-desktop"),
            Some(help(t!("settings-notification-desktop-help"))),
            Some(Applies::Now),
            ui::switch(
                room.chat_notifications,
                Some(|on_off| on(Msg::ChatNotifications(on_off))),
            ),
        ),
        setting(
            t!("settings-bubble-over-video"),
            Some(help(t!("settings-bubble-over-video-help"))),
            Some(Applies::Now),
            ui::switch(
                room.chat_bubbles,
                Some(|on_off| on(Msg::ChatBubbles(on_off))),
            ),
        ),
    ]);
    let interface_sounds = setting(
        t!("settings-sounds-interface"),
        Some(help(t!("settings-sounds-interface-help"))),
        None,
        ui::switch(
            notifications.interface_sounds,
            Some(|on_off| on(Msg::InterfaceSounds(on_off))),
        ),
    );
    let interface_volume = notifications.interface_volume;
    let interface_volume_row = setting(
        t!("settings-volume-interface"),
        Some(help(t!("settings-volume-interface-help"))),
        None,
        container(ui::slider(
            0..=100,
            interface_volume,
            5,
            DEFAULT_INTERFACE_VOLUME,
            Some(if interface_volume == 0 {
                Icon::VolumeOff
            } else {
                Icon::Volume
            }),
            t!("settings-percent", percent = interface_volume),
            if interface_volume == 0 || !notifications.interface_sounds {
                SliderClass::AccentMuted
            } else {
                SliderClass::Accent
            },
            |percent| on(Msg::InterfaceVolume(percent)),
            Some(on(Msg::InterfaceVolumeDone)),
        ))
        .width(Length::Fixed(TONE_SELECT_WIDTH + 110.0)),
    );
    groups(vec![
        ui::section(
            t!("settings-sound"),
            None,
            vec![
                volume_row,
                interface_sounds,
                interface_volume_row,
                cue_previews(),
            ],
        ),
        ui::section(
            t!("settings-notices-in-room"),
            Some(t!("settings-notices-in-room-help").to_owned()),
            rows(&[SoundEvent::MemberJoined, SoundEvent::MemberLeft]),
        ),
        ui::section(
            t!("settings-notices-as-host"),
            Some(t!("settings-notices-as-host-help").to_owned()),
            rows(&[SoundEvent::JoinRequest]),
        ),
        ui::section(
            t!("settings-notices-for-you"),
            Some(t!("settings-notices-for-you-help").to_owned()),
            rows(&[
                SoundEvent::Invitation,
                SoundEvent::Admitted,
                SoundEvent::BecameHost,
                SoundEvent::FriendRequest,
            ]),
        ),
        column![
            ui::section(
                t!("settings-chat-room"),
                Some(t!("settings-chat-room-help").to_owned()),
                chat,
            ),
            container(note(files)).padding(Padding::from([0.0, space::M])),
        ]
        .spacing(space::XS)
        .into(),
    ])
}

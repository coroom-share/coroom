use super::*;
use iced_widget::column;

impl App {
    pub(crate) fn dialog_view<'a>(&'a self, dialog: &'a Dialog) -> Element<'a, Message> {
        let cancel = || ui::normal(t!("app-cancel"), Some(Message::CloseDialog)).into();
        let confirm = |label: &'static str, destructive: bool| -> Element<'_, Message> {
            if destructive {
                ui::destructive(label, Some(Message::ConfirmDialog)).into()
            } else {
                ui::primary(label, Some(Message::ConfirmDialog)).into()
            }
        };
        let fill = || ui::fill();
        let (title, text, actions): (String, String, Vec<Element<'_, Message>>) = match dialog {
            Dialog::RemoveFriend { name, .. } => (
                t!("app-remove-a-name-your-friends", name = name),
                t!("app-you-will-both-stop-see-yes-other", name = name),
                vec![fill(), cancel(), confirm(t!("app-remove"), true)],
            ),
            Dialog::Kick { name, .. } => (
                t!("app-kick-a-name", name = name),
                t!("app-leaves-room-moment").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-kick"), true)],
            ),
            Dialog::StopSharing => (
                t!("app-stop-share").to_owned(),
                t!("app-room-closes-and-everyone").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-stop-share-2"), true)],
            ),
            Dialog::Leave => (
                t!("app-quit-room").to_owned(),
                t!("app-you-will-stop-see-and-control").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-quit"), true)],
            ),
            Dialog::SignOut => (
                t!("app-sign-out-2").to_owned(),
                t!("app-delete-credentials-this").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-sign-out"), true)],
            ),
            Dialog::QuitWhileHosting => (
                t!("app-close-room-and-quit").to_owned(),
                t!("app-you-are-sharing-screen-quit").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-close-and-quit"), true)],
            ),
            Dialog::QuitWhileGuest => (
                t!("app-quit-room-and-close").to_owned(),
                t!("app-you-will-stop-see-and-control").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-quit-and-close"), true)],
            ),
            Dialog::SwitchServerWhileHosting => (
                t!("app-close-room-and-change-server").to_owned(),
                t!("app-change-server-closes-room").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-close-and-change"), true)],
            ),
            Dialog::ForgetServer { host, .. } => (
                t!("app-remove-host-ready", host = host),
                t!("app-remove-server-text").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-remove"), true)],
            ),
            Dialog::RevokeDevice { name, .. } => (
                t!("app-close-session-name", name = name),
                t!("app-that-device-left-unlinked-your").to_owned(),
                vec![fill(), cancel(), confirm(t!("app-sign-out"), true)],
            ),
            Dialog::OfferHandoff { name, .. } => (
                t!("app-hand-over-room-a-name", name = name),
                t!("app-hand-over-room-text", name = name),
                vec![fill(), cancel(), confirm(t!("app-hand-over-room"), false)],
            ),
            Dialog::HandoffOffered { host } => (
                t!("app-name-you-hands-over-room", name = host),
                t!("app-you-hands-over-room-text").to_owned(),
                vec![
                    fill(),
                    ui::normal(
                        t!("app-not-now"),
                        Some(Message::Guest(guest::Msg::DeclineHandoff)),
                    )
                    .into(),
                    confirm(t!("app-open-my-room"), false),
                ],
            ),
            Dialog::SessionEnded { title, text } => (
                title.clone(),
                text.clone(),
                vec![fill(), confirm(t!("app-return-home"), false)],
            ),
            Dialog::SafetyNumber {
                name,
                fingerprint,
                number,
            } => {
                let body = column![
                    ui::body(t!("app-compare-these-numbers-with-name-by", name = name))
                        .wrapping(iced_core::text::Wrapping::WordOrGlyph),
                    ui::copy_field(number.as_str(), Message::Copy(number.clone())),
                    ui::caption(t!(
                        "app-fingerprint-name-fingerprint",
                        name = name,
                        fingerprint = fingerprint
                    ))
                    .wrapping(iced_core::text::Wrapping::Glyph),
                ]
                .spacing(12);
                return ui::dialog(
                    t!("app-safety-number-with-name", name = name),
                    body,
                    vec![
                        fill(),
                        ui::normal(t!("app-close"), Some(Message::CloseDialog)).into(),
                    ],
                );
            }
        };
        ui::dialog(
            title,
            ui::body(text).wrapping(iced_core::text::Wrapping::WordOrGlyph),
            actions,
        )
    }
}

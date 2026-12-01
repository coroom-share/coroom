use super::*;
use iced_widget::column;

pub(super) fn security_details<'a>(app: &'a App, account: &'a AccountInfo) -> Element<'a, Message> {
    let open = app.account_page.details;
    let toggle = coroom_ui::animate::button(
        row![
            icon_with(Icon::Fingerprint, 20.0, SvgClass::Secondary),
            column![
                ui::strong(t!("account-details-safety")),
                ui::secondary(t!("account-details-safety-help")).wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(2)
            .width(Length::Fill),
            icon_with(
                if open {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                },
                18.0,
                SvgClass::Secondary
            ),
        ]
        .spacing(space::S)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([10.0, 16.0]))
    .width(Length::Fill)
    .class(ButtonClass::Flat)
    .on_press(Message::Account(Msg::ToggleDetails));
    let rows = column![
        iced_widget::rule::horizontal(1),
        copy_row(
            t!("account-identity-this-computer"),
            t!("account-identity-this-computer-help"),
            account.fingerprint.as_str(),
        )
    ];
    container(column![toggle, Collapse::new(rows, details_shown(app))])
        .width(Length::Fill)
        .class(ContainerClass::Card)
        .into()
}

use super::*;
use iced_widget::column;

mod add_server;
mod probe;
mod servers;
mod sign_in;

use add_server::*;
use probe::*;
use servers::*;
use sign_in::*;

pub fn view(app: &App) -> Element<'_, Message> {
    let state = &app.login;
    let brand = column![
        icon_with(Icon::Coroom, BRAND_MARK, SvgClass::Accent),
        column![
            ui::title(crate::ui::runner::TITLE),
            ui::secondary(t!("login-game-remote-with-friends-encrypted"))
        ]
        .spacing(space::XXS)
        .align_x(Alignment::Center)
    ]
    .spacing(space::S)
    .align_x(Alignment::Center);
    let body: Element<'_, Message> = match state.step {
        Step::Servers => servers(app),
        Step::AddServer => add_server(app),
        Step::SignIn => sign_in(app),
    };
    let mut content = Column::new()
        .spacing(space::L)
        .align_x(Alignment::Center)
        .push(brand);
    if let Some(error) = &state.error {
        content = content.push(
            container(ui::banner(Tone::Error, error.as_str(), None)).max_width(size::NARROW),
        );
    }
    content = content.push(container(body).max_width(size::NARROW).width(Length::Fill));
    let body = scrollable(
        container(content)
            .padding(Padding {
                top: space::M,
                right: space::L,
                bottom: space::XL * 1.5,
                left: space::L,
            })
            .center_x(Length::Fill),
    )
    .height(Length::Fill);
    column![iced_widget::rule::horizontal(1), header(app), body].into()
}

pub(super) fn header(app: &App) -> Element<'_, Message> {
    let back = can_go_back(app).then(|| {
        ui::icon_button(
            Icon::ArrowLeft,
            t!("login-return-shortcut"),
            Some(Message::Shortcut(crate::ui::app::Shortcut::Back)),
        )
    });
    container(
        row![
            ui::slot(back),
            ui::fill(),
            ui::with_tooltip(
                ui::button_with(
                    Kind::Flat,
                    t!("app-diagnostics"),
                    Some(Icon::Stethoscope),
                    Some(Message::Diagnostics(
                        crate::ui::screens::diagnostics::Msg::Open
                    )),
                ),
                t!("app-open-diagnostics"),
            ),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding(Padding::from([0.0, space::M]))
    .center_y(Length::Fixed(crate::ui::app::HEADERBAR_HEIGHT))
    .into()
}

pub(super) fn on(msg: Msg) -> Message {
    Message::Login(msg)
}

pub(super) fn form_card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(FORM_PADDING)
        .width(Length::Fill)
        .class(ContainerClass::Card)
        .into()
}

pub(super) fn phase(app: &App) -> f32 {
    let state = &app.login;
    let since = match &state.probe {
        _ if state.busy || state.restoring => state.waiting_since,
        Probe::Checking { since, .. } => *since,
        _ => app.now,
    };
    app.now.duration_since(since).as_secs_f32() / 1.4
}

pub(super) fn waiting<'a>(
    app: &'a App,
    label: &'a str,
    lead: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut block = column![ui::progress(label, None, phase(app))].spacing(space::XS);
    if let Some(seconds) = silent_seconds(&app.login, app.now) {
        block = block.push(
            ui::secondary(t!("login-server-yet-not-answers", segundos = seconds))
                .wrapping(Wrapping::WordOrGlyph)
                .width(Length::Fill),
        );
    }
    block
        .push(
            row![
                ui::slot(lead),
                ui::fill(),
                ui::normal(t!("app-cancel"), Some(on(Msg::CancelWait)))
            ]
            .spacing(space::XS)
            .align_y(Alignment::Center),
        )
        .into()
}

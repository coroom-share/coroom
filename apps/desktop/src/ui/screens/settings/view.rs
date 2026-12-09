use super::*;

mod about;
mod accents;
mod appearance;
mod audio;
mod gamepads;
mod network;
mod notifications;
mod room;
mod server;
mod shortcuts;
mod sounds;
mod updates;
mod video;
mod voice;

pub(super) use about::*;
pub(super) use accents::*;
pub(super) use appearance::*;
pub(super) use audio::*;
pub(super) use gamepads::*;
pub(super) use network::*;
pub(super) use notifications::*;
pub(super) use room::*;
pub(super) use server::*;
pub(super) use shortcuts::*;
pub(super) use sounds::*;
pub(super) use updates::*;
pub(super) use video::*;
pub(super) use voice::*;

pub const ROW_ID: &str = "setting:";

pub const NAV_ID: &str = "settings-nav:";

pub fn view(app: &App) -> Element<'_, Message> {
    let state = &app.settings_page;
    let offline = app.server_status.online == Some(false);
    let chosen = SettingsPage::ALL
        .iter()
        .position(|page| *page == state.page);
    let entries =
        Column::with_children(SettingsPage::ALL.iter().enumerate().map(|(index, page)| {
            let selected = state.page == *page;
            let alert = (*page == SettingsPage::Network && offline).then(|| ui::dot(Tone::Error));
            let line = row![
                icon_with(
                    page.icon(),
                    18.0,
                    if selected {
                        SvgClass::Accent
                    } else {
                        SvgClass::Text
                    }
                ),
                text(page.label())
                    .size(type_size::BODY)
                    .font(if selected {
                        coroom_ui::font::SEMIBOLD
                    } else {
                        coroom_ui::font::UI
                    })
                    .width(Length::Fill),
                ui::reserved(size::DOT, size::DOT, alert),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center);
            container(
                coroom_ui::animate::button(line)
                    .padding(Padding::from([9.0, 12.0]))
                    .width(Length::Fill)
                    .class(if selected {
                        ButtonClass::Segment { selected: true }
                    } else {
                        ButtonClass::Nav { selected: false }
                    })
                    .on_press(on(Msg::Page(*page))),
            )
            .id(Id::from(format!("{NAV_ID}{index}")))
            .into()
        }))
        .spacing(2);
    let nav = container(coroom_ui::animate::Segments::new(
        entries,
        chosen,
        ButtonClass::Nav { selected: true },
    ))
    .padding(Padding::from([space::M, space::S]))
    .width(Length::Fixed(NAV_WIDTH))
    .height(Length::Fill);
    let content: Element<'_, Message> = match state.page {
        SettingsPage::Help => crate::ui::readiness::page(app),
        SettingsPage::Network => network(app),
        SettingsPage::Audio => audio(app),
        SettingsPage::Video => video(app),
        SettingsPage::Room => room(app),
        SettingsPage::Notifications => notifications(app),
        SettingsPage::Gamepads => gamepads(app),
        SettingsPage::Shortcuts => shortcuts(app),
        SettingsPage::Appearance => appearance(app),
        SettingsPage::About => about(app),
    };
    row![
        nav,
        iced_widget::rule::vertical(1),
        container(ui::page(("settings", state.page), content)).width(Length::Fill)
    ]
    .height(Length::Fill)
    .into()
}

pub(super) const NAV_WIDTH: f32 = 220.0;

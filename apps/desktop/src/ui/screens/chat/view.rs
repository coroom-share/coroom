use super::*;
use iced_widget::column;

mod badges;
mod composer;
mod cover;
mod message;
mod messages;
mod picture;
mod tray;
mod viewer;

pub use badges::*;
use composer::*;
use cover::*;
use message::*;
use messages::messages;
pub use messages::to_the_end;
use picture::*;
use tray::*;
pub use viewer::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Window,
    Overlay,
}

#[derive(Clone, Copy)]
pub(super) struct Look {
    pub(super) surface: Surface,
    pub(super) accent: Color,
    pub(super) density: f32,
}

impl Look {
    pub(super) fn new(app: &App, surface: Surface) -> Self {
        let accent = match surface {
            Surface::Overlay => Palette::new(Mode::Dark, app.accent()).accent_text.color(),
            Surface::Window => app.theme.palette.accent_text.color(),
        };
        Self {
            surface,
            accent,
            density: app.scale,
        }
    }

    pub(super) fn primary(self) -> TextClass {
        match self.surface {
            Surface::Overlay => TextClass::Overlay,
            Surface::Window => TextClass::Primary,
        }
    }

    pub(super) fn secondary(self) -> TextClass {
        match self.surface {
            Surface::Overlay => TextClass::OverlaySecondary,
            Surface::Window => TextClass::Secondary,
        }
    }

    pub(super) fn bubble(self, own: bool) -> ContainerClass {
        match (self.surface, own) {
            (Surface::Overlay, _) => ContainerClass::OverlaySegmented,
            (Surface::Window, true) => ContainerClass::CodeCell {
                radius: radius::CONTROL,
            },
            (Surface::Window, false) => ContainerClass::Code,
        }
    }
}

pub(super) fn key_binding(press: KeyPress) -> Option<Binding<Message>> {
    use iced_core::keyboard::{Key, key::Named};
    if matches!(press.status, text_editor::Status::Focused { .. })
        && matches!(press.key.as_ref(), Key::Named(Named::Enter))
    {
        return Some(if press.modifiers.shift() {
            Binding::Enter
        } else {
            Binding::Custom(Message::Chat(Msg::Send))
        });
    }
    match Binding::from_key_press(press) {
        Some(Binding::Paste) => Some(Binding::Custom(Message::Chat(Msg::Picture(
            PictureMsg::Paste,
        )))),
        binding => binding,
    }
}

pub fn panel(app: &App, surface: Surface) -> Element<'_, Message> {
    let look = Look::new(app, surface);
    let body = column![messages(app, look), composer(app, look)].height(Length::Fill);
    let drop = drop_layer(app);
    match surface {
        Surface::Overlay => Night::over(stack![body, drop], Some(app.dark)),
        Surface::Window => {
            let body = column![header(app), body].height(Length::Fill);
            container(stack![body, drop])
                .width(Length::Fill)
                .height(Length::Fill)
                .class(ContainerClass::Card)
                .into()
        }
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    panel(app, Surface::Window)
}

pub(super) fn header(app: &App) -> Element<'_, Message> {
    let host = app.guest.is_none() && app.host.is_open();
    let content: Element<'_, Message> = if app.chat.confirm_clear {
        row![
            ui::strong(t!("chat-clear-for-everyone")).width(Length::Fill),
            ui::flat(t!("chat-cancel"), Some(Message::Chat(Msg::CancelClear))),
            ui::destructive(t!("chat-clear"), Some(Message::Chat(Msg::ConfirmClear))),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .into()
    } else {
        let mut line = row![
            icon_with(Icon::Chat, size::ICON, SvgClass::Text),
            ui::strong(t!("chat-title")).width(Length::Fill),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center);
        if host {
            line = line.push(ui::icon_button(
                Icon::Eraser,
                t!("chat-clear-chat"),
                (!app.chat.entries.is_empty()).then_some(Message::Chat(Msg::AskClear)),
            ));
        }
        line.into()
    };
    container(content)
        .padding(Padding::from([space::XS, space::S]))
        .height(Length::Fixed(size::CONTROL + space::S))
        .center_y(Length::Fixed(size::CONTROL + space::S))
        .into()
}

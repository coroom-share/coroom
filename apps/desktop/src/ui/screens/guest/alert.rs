use super::*;

pub const DIMMED: f32 = 0.5;

pub const MENU_ACTION_WIDTH: f32 = 88.0;

const ACTION_INSET: f32 = 4.0;

const ACTION_PADDING: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    Unreachable,
    ConnectionLost,
    NoVideo,
    AudioLost { input: bool },
}

impl Alert {
    pub fn text(self) -> &'static str {
        match self {
            Alert::Unreachable => t!("notice-reconnect-failed"),
            Alert::ConnectionLost => t!("notice-connection-lost"),
            Alert::NoVideo => t!("notice-no-video"),
            Alert::AudioLost { .. } => t!("notice-audio-lost"),
        }
    }

    pub fn action(self) -> Option<(&'static str, Message)> {
        match self {
            Alert::Unreachable => Some((t!("notice-join-again"), on(Msg::JoinAgain))),
            Alert::AudioLost { .. } => Some((t!("notice-choose"), on(Msg::ToggleDevices))),
            Alert::ConnectionLost | Alert::NoVideo => None,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Alert::Unreachable => Tone::Error,
            Alert::ConnectionLost | Alert::NoVideo | Alert::AudioLost { .. } => Tone::Warning,
        }
    }

    pub fn retrying(self) -> bool {
        matches!(self, Alert::ConnectionLost | Alert::NoVideo)
    }
}

impl State {
    pub fn alert(&self) -> Option<Alert> {
        if self.unreachable {
            Some(Alert::Unreachable)
        } else if self.connection_lost || self.reconnecting.is_some() {
            Some(Alert::ConnectionLost)
        } else if self.phase == Phase::Video && self.stall_shown(self.now) {
            Some(Alert::NoVideo)
        } else {
            self.audio_lost.map(|input| Alert::AudioLost { input })
        }
    }

    pub fn dimmed(&self) -> bool {
        self.alert()
            .is_some_and(|alert| !matches!(alert, Alert::AudioLost { .. }))
    }
}

pub(super) fn alert_layer<'a>(app: &'a App, state: &'a State) -> Option<Element<'a, Message>> {
    let alert = state.alert()?;
    let menu = match alert {
        Alert::AudioLost { input } if state.device_menu => Some(
            coroom_ui::beak::with_beak(
                device_menu(app, input),
                ContainerClass::Overlay,
                ACTION_INSET + MENU_ACTION_WIDTH / 2.0,
            )
            .into(),
        ),
        _ => None,
    };
    Some(
        container(
            iced_widget::column![alert_view(alert), ui::slot(menu)]
                .spacing(space::XS)
                .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .padding(Padding {
            top: BELOW_BAR,
            ..Padding::new(space::S)
        })
        .into(),
    )
}

pub fn alert_view<'a>(alert: Alert) -> Element<'a, Message> {
    let mut line = row![ui::dot(alert.tone())]
        .spacing(space::XS)
        .align_y(Alignment::Center);
    if alert.retrying() {
        line = line.push(icon_with(Icon::Refresh, 14.0, SvgClass::Overlay));
    }
    let menu = matches!(alert, Alert::AudioLost { .. });
    line = line.push(
        text(alert.text())
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None)
            .width(if menu { Length::Fill } else { Length::Shrink }),
    );
    let mut padding = Padding::from([4.0, 12.0]);
    if let Some((label, message)) = alert.action() {
        padding.right = ACTION_INSET;
        let width = match alert {
            Alert::AudioLost { .. } => Length::Fixed(MENU_ACTION_WIDTH - 2.0 * ACTION_PADDING),
            _ => Length::Shrink,
        };
        line = line.push(
            container(
                button(
                    text(label)
                        .size(type_size::SECONDARY)
                        .font(coroom_ui::font::SEMIBOLD)
                        .class(TextClass::Overlay)
                        .width(width)
                        .align_x(Horizontal::Center),
                )
                .padding(Padding::from([4.0, ACTION_PADDING]))
                .class(ButtonClass::Overlay { active: false })
                .on_press(message),
            )
            .class(ContainerClass::OverlaySegmented),
        );
    }
    container(line)
        .padding(padding)
        .width(if menu {
            Length::Fixed(DEVICE_MENU_WIDTH)
        } else {
            Length::Shrink
        })
        .height(Length::Fixed(PILL_HEIGHT))
        .center_y(Length::Fixed(PILL_HEIGHT))
        .class(ContainerClass::OverlayPill)
        .into()
}

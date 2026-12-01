use super::*;

pub const DIMMED: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    Unreachable,
    ConnectionLost,
    NoVideo,
}

impl Alert {
    pub fn text(self) -> &'static str {
        match self {
            Alert::Unreachable => t!("notice-reconnect-failed"),
            Alert::ConnectionLost => t!("notice-connection-lost"),
            Alert::NoVideo => t!("notice-no-video"),
        }
    }

    pub fn action(self) -> Option<(&'static str, Message)> {
        match self {
            Alert::Unreachable => Some((t!("notice-join-again"), on(Msg::JoinAgain))),
            Alert::ConnectionLost | Alert::NoVideo => None,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Alert::Unreachable => Tone::Error,
            Alert::ConnectionLost | Alert::NoVideo => Tone::Warning,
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
        } else if self.reconnecting.is_some() {
            Some(Alert::ConnectionLost)
        } else if self.phase == Phase::Video && self.stall_shown(self.now) {
            Some(Alert::NoVideo)
        } else {
            None
        }
    }

    pub fn dimmed(&self) -> bool {
        self.alert().is_some()
    }
}

pub(super) fn alert_layer<'a>(state: &State) -> Option<Element<'a, Message>> {
    let alert = state.alert()?;
    Some(
        container(alert_view(alert))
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
    line = line.push(
        text(alert.text())
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None),
    );
    let mut padding = Padding::from([4.0, 12.0]);
    if let Some((label, message)) = alert.action() {
        padding.right = 4.0;
        line = line.push(
            container(
                button(
                    text(label)
                        .size(type_size::SECONDARY)
                        .font(coroom_ui::font::SEMIBOLD)
                        .class(TextClass::Overlay),
                )
                .padding(Padding::from([4.0, 12.0]))
                .class(ButtonClass::Overlay { active: false })
                .on_press(message),
            )
            .class(ContainerClass::OverlaySegmented),
        );
    }
    container(line)
        .padding(padding)
        .height(Length::Fixed(PILL_HEIGHT))
        .center_y(Length::Fixed(PILL_HEIGHT))
        .class(ContainerClass::OverlayPill)
        .into()
}

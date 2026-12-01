use super::*;
use iced_widget::column;

impl App {
    pub(crate) fn rail_footer<'a>(
        &'a self,
        room: &'a host::Room,
        wide: bool,
    ) -> Element<'a, Message> {
        use coroom_ui::icon::{Icon, icon_with};
        use coroom_ui::style::{ButtonClass, SvgClass};
        use coroom_ui::tokens::{size, space};
        let voice = &room.voice;
        let muted = voice.mic_muted;
        let (mic_icon, mic_label, mic_tip) = if !voice.enabled {
            (
                Icon::MicOff,
                t!("app-without-microphone"),
                t!("app-without-microphone-detail"),
            )
        } else if muted {
            (
                Icon::MicOff,
                t!("app-microphone-muted"),
                t!("app-unmute-your-microphone"),
            )
        } else {
            (Icon::Mic, t!("app-microphone-open"), t!("app-mute-you"))
        };
        let mic_tint = if voice.enabled && muted {
            SvgClass::Tone(Tone::Error)
        } else {
            SvgClass::Text
        };
        let on_mic = voice
            .enabled
            .then(|| Message::Host(host::Msg::SelfMute(!muted)));
        let requests = self.host.join_requests.len();
        let requests_tip = match self.host.join_requests.as_slice() {
            [] => String::new(),
            [one] => t!("app-name-asks-join", name = one.name.as_str()),
            many => t!("app-n-ask-join", n = many.len()),
        };
        let line =
            |icon: Icon, tint: SvgClass, label: Element<'a, Message>| -> Element<'a, Message> {
                row![icon_with(icon, size::ICON, tint), label]
                    .spacing(space::XS)
                    .height(Length::Fill)
                    .align_y(Alignment::Center)
                    .into()
            };
        let (mic, pending): (Element<'a, Message>, Option<Element<'a, Message>>) = if wide {
            let mic = coroom_ui::animate::button(line(
                mic_icon,
                mic_tint,
                ui::one_line(mic_label, ui::badge_text).into(),
            ))
            .width(Length::Fill)
            .height(Length::Fixed(size::CONTROL))
            .padding(Padding::from([0.0, space::S]))
            .class(ButtonClass::Flat)
            .on_press_maybe(on_mic);
            let pending = (requests > 0).then(|| {
                coroom_ui::animate::button(line(
                    Icon::UserPlus,
                    SvgClass::Accent,
                    ui::one_line(requests_tip.clone(), ui::badge_text).into(),
                ))
                .width(Length::Fill)
                .height(Length::Fixed(size::CONTROL))
                .padding(Padding::from([0.0, space::S]))
                .class(ButtonClass::Flat)
                .on_press(Message::Navigate(Page::Host))
                .into()
            });
            (ui::rail_tooltip(mic, mic_tip), pending)
        } else {
            let mic = coroom_ui::animate::button(iced_widget::center(icon_with(
                mic_icon,
                size::ICON,
                mic_tint,
            )))
            .width(Length::Fixed(size::CONTROL))
            .height(Length::Fixed(size::CONTROL))
            .padding(0)
            .class(ButtonClass::Flat)
            .press_scale(true)
            .on_press_maybe(on_mic);
            let pending = (requests > 0).then(|| {
                ui::rail_tooltip(
                    coroom_ui::animate::button(
                        row![
                            icon_with(Icon::UserPlus, size::ICON, SvgClass::Accent),
                            ui::badge_text(requests.to_string())
                        ]
                        .spacing(2)
                        .align_y(Alignment::Center),
                    )
                    .height(Length::Fixed(size::CONTROL))
                    .padding(Padding::from([0.0, 4.0]))
                    .class(ButtonClass::Flat)
                    .on_press(Message::Navigate(Page::Host)),
                    requests_tip.clone(),
                )
            });
            (ui::rail_tooltip(mic, mic_tip), pending)
        };
        let width = if wide {
            ui::RAIL_WIDE - 2.0 * space::XS
        } else {
            ui::RAIL_ITEM
        };
        column![
            container(mic).id(iced_widget::Id::new(RAIL_MIC_ID)),
            ui::reserved(width, size::CONTROL, pending),
            iced_widget::rule::horizontal(1),
        ]
        .spacing(2)
        .width(Length::Fixed(width))
        .align_x(Alignment::Center)
        .into()
    }
}

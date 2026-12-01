use super::*;

pub(super) fn pill_view<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let pill = pill(state, app.now);
    let sep = || {
        text("·")
            .size(type_size::SECONDARY)
            .class(TextClass::OverlaySecondary)
    };
    let strong = |content: String| {
        text(content)
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None)
    };
    let secondary = |content: String| {
        text(content)
            .size(type_size::SECONDARY)
            .class(TextClass::OverlaySecondary)
            .wrapping(Wrapping::None)
    };
    let tone = pill.tone.unwrap_or(Tone::Neutral);
    let reconnecting = pill.reconnecting;
    let lead = |value: String| {
        let mut lead = row![ui::dot(tone)]
            .spacing(space::XS)
            .align_y(Alignment::Center);
        if reconnecting {
            lead = lead.push(icon_with(Icon::Refresh, 14.0, SvgClass::Overlay));
        }
        lead.push(strong(value))
    };
    let steady =
        |content: Element<'a, Message>, slot: usize, key: String| -> Element<'a, Message> {
            ui::steady([], content)
                .keep_widest_in(&state.pill_widest[slot], key)
                .into()
        };
    let segment = |content: Element<'a, Message>, message: Message| {
        button(content)
            .padding(Padding::from([4.0, 8.0]))
            .class(ButtonClass::Overlay { active: false })
            .on_press(message)
    };
    let connection = on(Msg::TogglePanel(Tab::Connection));
    let content: Element<'a, Message> = if pill.relayed && !pill.reconnecting {
        let mut relay = row![strong(pill.route.clone().unwrap_or_default())]
            .spacing(space::XS)
            .align_y(Alignment::Center);
        if let Some(reason) = pill.reason.clone() {
            relay = relay.push(sep()).push(secondary(reason));
        }
        row![
            ui::with_tooltip(
                segment(
                    steady(
                        lead(pill.lead.clone()).into(),
                        0,
                        pill_key("lead", &[Some(&pill.lead)])
                    ),
                    connection
                ),
                t!("room-latency-tip")
            ),
            sep(),
            ui::with_tooltip(
                segment(
                    steady(
                        relay.into(),
                        1,
                        pill_key("relay", &[pill.route.as_deref(), pill.reason.as_deref()])
                    ),
                    Message::Diagnostics(diagnostics::Msg::Open)
                ),
                t!("room-by-relay")
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center)
        .into()
    } else {
        let mut all = lead(pill.lead.clone());
        if let Some(route) = pill.route.clone() {
            all = all.push(sep()).push(strong(route));
        }
        if let Some(reason) = pill.reason.clone() {
            all = all.push(sep()).push(secondary(reason));
        }
        let key = pill_key(
            if pill.reconnecting {
                "reconnecting"
            } else {
                "all"
            },
            &[
                Some(&pill.lead),
                pill.route.as_deref(),
                pill.reason.as_deref(),
            ],
        );
        ui::with_tooltip(
            segment(steady(all.into(), 0, key), connection),
            t!("room-latency-tip"),
        )
    };
    container(content)
        .padding(2)
        .height(Length::Fixed(PILL_HEIGHT))
        .center_y(Length::Fixed(PILL_HEIGHT))
        .class(ContainerClass::OverlayPill)
        .into()
}

pub fn pill_key(segment: &str, parts: &[Option<&str>]) -> String {
    let mut key = segment.to_owned();
    for part in parts {
        key.push('|');
        let mut in_number = false;
        for c in part.unwrap_or_default().chars() {
            let digit = c.is_ascii_digit();
            if !digit {
                key.push(c);
            } else if !in_number {
                key.push('#');
            }
            in_number = digit;
        }
    }
    key
}

use super::*;

pub(in crate::ui::screens::settings) const PORT_WIDTH: f32 = 140.0;

pub(in crate::ui::screens::settings) fn net(app: &App) -> Element<'_, Message> {
    let net = &app.settings.network;
    let state = &app.settings_page;
    let port_text = state.port.clone().unwrap_or_else(|| {
        if net.local_port == 0 {
            String::new()
        } else {
            net.local_port.to_string()
        }
    });
    let error = state.port_error.as_deref();
    let shake = error.map(|error| {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        error.hash(&mut hasher);
        hasher.finish()
    });
    let input = text_input(t!("settings-anyone"), &port_text)
        .padding(Padding::from([8.0, 12.0]))
        .size(type_size::BODY)
        .font(coroom_ui::font::UI)
        .class(if error.is_some() {
            InputClass::Invalid
        } else {
            InputClass::Normal
        })
        .on_input(|value| on(Msg::Port(value)))
        .id("local-port")
        .width(Length::Fixed(PORT_WIDTH));
    let port_help = t!("settings-port-local-help");
    let port_below = match error {
        Some(error) => help_error(error),
        None => help(port_help),
    };
    ui::section(
        t!("settings-network"),
        None,
        vec![
            setting(
                t!("settings-force-relay"),
                Some(help(t!("settings-force-relay-help"))),
                Some(Applies::NextRoom),
                ui::switch(net.force_relay, Some(|on_off| on(Msg::ForceRelay(on_off)))),
            ),
            setting(
                t!("settings-open-port-in-router"),
                Some(help(t!("settings-open-port-in-router-help"))),
                Some(Applies::NextRoom),
                ui::switch(
                    net.port_mapping,
                    Some(|on_off| on(Msg::PortMapping(on_off))),
                ),
            ),
            setting(
                t!("settings-port-local"),
                Some(varying(
                    vec![
                        port_help.to_owned(),
                        t!("settings-port-1024-a-65535").to_owned(),
                    ],
                    port_below,
                )),
                Some(Applies::NextRoom),
                coroom_ui::animate::Shake::new(input, shake),
            ),
        ],
    )
}

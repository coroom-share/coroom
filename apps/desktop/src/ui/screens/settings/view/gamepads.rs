use super::*;

pub(in crate::ui::screens::settings) fn gamepads<'a>(app: &'a App) -> Element<'a, Message> {
    let input = &app.settings.input;
    let auto_help = t!("settings-controller-automatic-help").to_owned();
    let auto_control =
        || -> Element<'a, Message> { ui::secondary(t!("settings-last-connect")).into() };
    let back_to_auto = || -> Element<'a, Message> {
        ui::normal(t!("settings-use-last-connect"), Some(on(Msg::PadAuto))).into()
    };
    let (pad_help, pad_control, variants) = match &input.pad {
        PadChoice::Auto => (auto_help.clone(), auto_control(), vec![auto_help]),
        PadChoice::Pad(key) => {
            let chosen = t!("settings-controller-chosen-help", name = key.name);
            (chosen.clone(), back_to_auto(), vec![auto_help, chosen])
        }
    };
    let pad_row = setting(
        t!("settings-controller-you-send"),
        Some(varying(variants, help(pad_help))),
        Some(Applies::Now),
        steady(vec![auto_control(), back_to_auto()], pad_control),
    );
    let max = coroom_session::input::max_gamepads();
    let slots = ui::segmented(
        std::iter::once((t!("settings-first-free").to_owned(), 0u8))
            .chain((1..=max).map(|slot| (slot.to_string(), slot)))
            .map(|(label, slot)| {
                (
                    label.clone(),
                    on(Msg::PreferredSlot(choice(slot, label))),
                    input.preferred_slot == slot,
                )
            })
            .collect(),
    );
    groups(vec![
        crate::ui::controllers::section(app),
        ui::section(t!("settings-as-guest"), None, vec![pad_row]),
        ui::section(
            t!("settings-as-host"),
            None,
            vec![setting(
                t!("settings-slot-preferred"),
                Some(help(t!("settings-slot-preferred-help"))),
                None,
                slots,
            )],
        ),
    ])
}

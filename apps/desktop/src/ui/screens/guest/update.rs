use super::*;

pub fn place_panel(state: &mut State, tab: Option<Tab>, now: Instant, by_user: bool) {
    match (state.panel, tab) {
        (None, Some(_)) => {
            state.panel_at = now;
            state.closing = None;
            state.sound_menu = false;
            if by_user {
                cue(Cue::Open);
            }
        }
        (Some(old), None) => {
            state.closing = Some((old, now));
            if by_user {
                cue(Cue::Close);
            }
        }
        _ => {}
    }
    state.panel = tab;
    if tab.is_some() {
        state.reveal_bar(now);
    }
}

pub(super) fn set_panel(app: &mut App, tab: Option<Tab>) -> Vec<Effect> {
    let now = app.now;
    if let Some(state) = app.guest.as_mut() {
        place_panel(state, tab, now, true);
    }
    chat::tab_changed(app, tab)
}

pub(super) fn toggle_panel(app: &mut App, tab: Tab) -> Vec<Effect> {
    let open = app.guest.as_ref().and_then(|state| state.panel);
    set_panel(app, (open != Some(tab)).then_some(tab))
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    if app.guest.is_none() {
        return Vec::new();
    }
    match msg {
        Msg::ToggleStats
        | Msg::TogglePeople
        | Msg::TogglePanel(_)
        | Msg::ShowTab(_)
        | Msg::ClosePanel => update_panel(app, msg),
        Msg::ToggleSoundMenu
        | Msg::Hear(..)
        | Msg::Volume(..)
        | Msg::VolumeDone(_)
        | Msg::GameVolume(_)
        | Msg::GameVolumeDone
        | Msg::ToggleMic
        | Msg::MicVolume(_)
        | Msg::MicVolumeDone
        | Msg::ToggleGame => update_voice(app, msg),
        Msg::Pads(..)
        | Msg::ChoosePad(_)
        | Msg::PickPad(_)
        | Msg::SendPickedPad
        | Msg::OpenPadPicker
        | Msg::ClosePadPicker => update_pads(app, msg),
        Msg::ToggleDevices | Msg::PickDevice(..) => update_devices(app, msg),
        _ => update_room(app, msg),
    }
}

fn update_panel(app: &mut App, msg: Msg) -> Vec<Effect> {
    let panel_tab = match msg {
        Msg::ToggleStats => Some(Tab::Connection),
        Msg::TogglePeople => Some(Tab::People),
        Msg::TogglePanel(tab) | Msg::ShowTab(tab) => Some(tab),
        _ => None,
    };
    if let Some(tab) = panel_tab
        && app.away_from_room()
    {
        let mut effects = app.update(Message::Navigate(Page::Host));
        if app
            .guest
            .as_ref()
            .is_some_and(|g| g.phase == Phase::Video || tab == Tab::Chat)
        {
            effects.extend(set_panel(app, Some(tab)));
        }
        return effects;
    }
    let connecting = app
        .guest
        .as_ref()
        .is_some_and(|state| state.phase == Phase::Connecting);
    match msg {
        Msg::ToggleStats | Msg::TogglePeople if connecting => Vec::new(),
        Msg::ToggleStats => toggle_panel(app, Tab::Connection),
        Msg::TogglePeople => toggle_panel(app, Tab::People),
        Msg::TogglePanel(tab) => toggle_panel(app, tab),
        Msg::ShowTab(tab) => set_panel(app, Some(tab)),
        Msg::ClosePanel => set_panel(app, None),
        _ => Vec::new(),
    }
}

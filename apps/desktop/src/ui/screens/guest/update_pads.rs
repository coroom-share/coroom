use super::*;

pub(super) fn update_pads(app: &mut App, msg: Msg) -> Vec<Effect> {
    let now = app.now;
    let Some(state) = app.guest.as_mut() else {
        return Vec::new();
    };
    match msg {
        Msg::Pads(pads, link) => {
            let before = app
                .guest
                .as_ref()
                .and_then(|state| pad_status(app, state, now));
            let Some(state) = app.guest.as_mut() else {
                return Vec::new();
            };
            let slot = state.stats.as_ref().and_then(|s| s.allowed.gamepad_slot);
            let own_lost = state
                .pads
                .as_ref()
                .and_then(|before| before.iter().find(|pad| pad.active))
                .is_some_and(|own| !pads.iter().any(|pad| pad.key == own.key));
            let notice = if own_lost {
                None
            } else {
                state
                    .pads
                    .as_ref()
                    .and_then(|before| pads_notice(before, &pads, slot.is_some()))
            };
            let waiting = slot.is_some() && link.raw.is_none() && pads.iter().any(|pad| pad.active);
            state.pad_asked_at = match (waiting, state.pad_asked_at) {
                (true, asked) => asked.or(Some(now)),
                (false, _) => None,
            };
            let pressed = link.pressed.clone();
            let fresh = state.pad_pressed_seen.is_some_and(|seen| pressed.0 != seen);
            state.pad_pressed_seen = Some(pressed.0);
            state.pads = Some(pads);
            state.pad_link = link;
            if fresh
                && let Some(key) = pressed.1
                && app
                    .guest
                    .as_ref()
                    .is_some_and(|state| picker_visible(app, state))
            {
                return update(app, Msg::ChoosePad(PadChoice::Pad(key)));
            }
            let after = app
                .guest
                .as_ref()
                .and_then(|state| pad_status(app, state, now))
                .filter(|after| after.problem.is_some());
            match after {
                _ if own_lost => app.toast(Tone::Warning, t!("notice-controller-lost")),
                Some(after) if before.as_ref() != Some(&after) => app.toast(after.tone, after.text),
                Some(_) => {}
                None => {
                    if let Some(notice) = notice {
                        app.toast(Tone::Info, notice);
                    }
                }
            }
        }
        Msg::ChoosePad(choice) => {
            state.pad_picker_open = false;
            app.settings.input.pad = choice.clone();
            return vec![Effect::SetPadChoice(choice), Effect::SaveSettings];
        }
        Msg::PickPad(key) => state.pad_pick = Some(key),
        Msg::SendPickedPad => {
            if let Some(key) = picker_choice(app, app.guest.as_ref().expect("sala")) {
                return update(app, Msg::ChoosePad(PadChoice::Pad(key)));
            }
        }
        Msg::OpenPadPicker => {
            state.pad_picker_open = true;
            state.pad_picker_dismissed = false;
            state.pad_pick = None;
        }
        Msg::ClosePadPicker => {
            state.pad_picker_open = false;
            state.pad_picker_dismissed = true;
        }
        _ => {}
    }
    Vec::new()
}

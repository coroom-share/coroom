use super::*;

pub(super) fn update_room(app: &mut App, msg: Msg) -> Vec<Effect> {
    let now = app.now;
    let fullscreen = app.fullscreen;
    let Some(state) = app.guest.as_mut() else {
        return Vec::new();
    };
    match msg {
        Msg::ToggleImmersive => {
            if state.video_off {
                return Vec::new();
            }
            let immersive = !state.immersive;
            state.set_immersive(immersive, now);
            return vec![Effect::SetImmersive(immersive)];
        }
        Msg::ForwardingChanged(forwarding) => state.set_forwarding(forwarding, now),
        Msg::ImmersiveChanged(immersive) => state.set_immersive(immersive, now),
        Msg::ToggleVideo => {
            if state.probe || state.phase != Phase::Video {
                return Vec::new();
            }
            state.video_off = !state.video_off;
            state.reveal_bar(now);
            let mut effects = Vec::new();
            if state.video_off {
                if state.immersive {
                    state.set_immersive(false, now);
                    state.notice = None;
                    effects.push(Effect::SetImmersive(false));
                }
            } else {
                state.video_at = Some(now);
            }
            effects.push(Effect::SetVideoPaused(state.video_off));
            return effects;
        }
        Msg::ToggleFullscreen => return vec![Effect::SetFullscreen(!fullscreen)],
        Msg::Leave => {
            if app.probe {
                return vec![Effect::Quit];
            }
            app.dialog = Some(Dialog::Leave);
        }
        Msg::Cancel => return leave(app),
        Msg::DeclineHandoff => {
            app.dialog = None;
            return vec![Effect::ReplyHandoff(None)];
        }
        Msg::PressAlert => {
            if let Some((_, Message::Guest(press))) = state.alert().and_then(Alert::action) {
                return update(app, press);
            }
        }
        Msg::JoinAgain => {
            let code = state.code.clone();
            if let Some(old) = app.guest.take() {
                old.feed.close();
            }
            return start(app, code);
        }
        Msg::Safety => {
            if let (Some(name), Some(number)) = (&state.host_name, &state.safety_number) {
                app.dialog = Some(Dialog::SafetyNumber {
                    name: name.clone(),
                    fingerprint: state.host_fingerprint.clone().unwrap_or_default(),
                    number: number.clone(),
                });
            }
        }
        Msg::Continue if state.feed.has_frame() => state.enter_video(now),
        _ => {}
    }
    Vec::new()
}

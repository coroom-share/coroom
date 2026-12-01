use super::*;
use coroom_session::remote::Trouble;

pub fn on_trouble(app: &mut App, trouble: Trouble, active: bool) -> Vec<Effect> {
    let now = app.now;
    let Some(state) = app.guest.as_mut() else {
        return Vec::new();
    };
    match trouble {
        Trouble::ConnectionLost => state.connection_lost = active,
        Trouble::ReconnectGaveUp if active => {
            state.connection_lost = false;
            state.reconnecting = None;
            state.unreachable = true;
            return vec![Effect::SetImmersive(false)];
        }
        Trouble::NoVideo => state.set_stalled(active, now),
        Trouble::AudioDeviceLost { output, .. } => {
            state.device_menu &= active;
            state.audio_lost = active.then_some(!output);
        }
        Trouble::ControllerDisconnected if active => controller_lost(app),
        _ => {}
    }
    Vec::new()
}

pub(super) fn controller_lost(app: &mut App) {
    let text = t!("notice-controller-lost");
    if !app.toasts.iter().any(|toast| toast.text == text) {
        app.toast(Tone::Warning, text);
    }
}

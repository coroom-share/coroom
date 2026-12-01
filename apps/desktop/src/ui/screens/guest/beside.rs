use super::*;

pub const BESIDE_MIN_VIDEO: f32 = 640.0;

pub const PANEL_SPAN: f32 = size::STATS_PANEL + 2.0 * space::S;

pub fn panel_beside(app: &App, state: &State) -> bool {
    state.phase == Phase::Video
        && state.panel.is_some()
        && !state.immersive
        && app.window.width - video_left(app) - PANEL_SPAN >= BESIDE_MIN_VIDEO
}

pub fn video_reserve(app: &App, state: &State) -> f32 {
    if panel_beside(app, state) {
        PANEL_SPAN - space::S
    } else {
        0.0
    }
}

pub(super) fn inset<'a>(content: Element<'a, Message>, reserve: f32) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            right: reserve,
            ..Padding::ZERO
        })
        .into()
}

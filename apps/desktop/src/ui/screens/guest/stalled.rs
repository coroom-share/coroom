use super::*;

pub const STALL_CUE: Duration = Duration::from_millis(500);
pub const STALL_EXIT: Duration = Duration::from_millis(200);

impl State {
    pub(super) fn set_stalled(&mut self, stalled: bool, now: Instant) {
        if stalled == self.video_stalled {
            return;
        }
        self.video_stalled = stalled;
        if stalled {
            self.stalled_at = Some(now);
            self.recovered_at = None;
        } else {
            let shown = self
                .stalled_at
                .is_some_and(|at| now.saturating_duration_since(at) >= STALL_CUE);
            self.stalled_at = None;
            self.recovered_at = shown.then_some(now);
        }
    }

    pub fn stall_cue(&self, now: Instant, fullscreen: bool, motion: Motion) -> Option<f32> {
        if self.phase != Phase::Video || self.pill_visible(now, fullscreen) {
            return None;
        }
        if let Some(at) = self.stalled_at {
            return (now.saturating_duration_since(at) >= STALL_CUE).then_some(0.0);
        }
        let at = self.recovered_at?;
        if self.motion(motion).is_off() {
            return None;
        }
        let t = now.saturating_duration_since(at).as_secs_f32() / STALL_EXIT.as_secs_f32();
        (t < 1.0).then(|| EXIT_EASING.value(t))
    }

    pub(super) fn stall_leaving(&self, now: Instant) -> bool {
        self.recovered_at
            .is_some_and(|at| now.saturating_duration_since(at) < STALL_EXIT)
    }

    pub(super) fn stall_deadlines(&self) -> [Option<Instant>; 2] {
        [
            self.stalled_at.map(|at| at + STALL_CUE),
            self.recovered_at.map(|at| at + STALL_EXIT),
        ]
    }
}

pub(super) fn stall_layer<'a>(
    app: &App,
    state: &State,
    motion: Motion,
) -> Option<Element<'a, Message>> {
    let hidden = state.stall_cue(app.now, app.fullscreen, motion)?;
    let lift = Vector::new(0.0, -(space::S + size::VIDEO_BAR) * hidden);
    Some(
        container(Shift::new(stall_view(), lift))
            .width(Length::Fill)
            .align_x(Horizontal::Center)
            .padding(Padding {
                top: space::S + (size::VIDEO_BAR - PILL_HEIGHT) / 2.0,
                ..Padding::ZERO
            })
            .into(),
    )
}

fn stall_view<'a>() -> Element<'a, Message> {
    let line = row![
        ui::dot(Tone::Warning),
        icon_with(Icon::Refresh, 14.0, SvgClass::Overlay),
        text(t!("room-video-stalled"))
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None),
        text("·")
            .size(type_size::SECONDARY)
            .class(TextClass::OverlaySecondary),
        text(t!("room-video-recovering"))
            .size(type_size::SECONDARY)
            .class(TextClass::OverlaySecondary)
            .wrapping(Wrapping::None),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    container(line)
        .padding(Padding::from([4.0, 12.0]))
        .height(Length::Fixed(PILL_HEIGHT))
        .center_y(Length::Fixed(PILL_HEIGHT))
        .class(ContainerClass::OverlayPill)
        .into()
}

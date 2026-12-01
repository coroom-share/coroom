use super::*;
use iced_widget::column;

pub(super) fn video<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let now = app.now;
    let motion = state.motion(app.motion());
    let immersive = state.immersive;
    let reserve = video_reserve(app, state);
    let base = if state.nothing_shared() {
        container(nothing_shared_view(app, state))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(ContainerClass::Video)
    } else if state.video_off {
        container(video_off_view(app, state))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(ContainerClass::Video)
    } else {
        container(inset(video_view(&state.feed), reserve))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(if state.feed.is_composited() {
                ContainerClass::Transparent
            } else {
                ContainerClass::Video
            })
    };

    let cover = state
        .cover(now, motion)
        .map(|left| inset(veil(ContainerClass::VideoCover(left)), reserve));
    let focus = (state.forwarding && !immersive && !app.fullscreen)
        .then(|| inset(veil(ContainerClass::VideoFocus), reserve));
    let bar_hidden = state.bar_hidden(now, motion).filter(|_| !immersive);
    let lift = |hidden: f32| Vector::new(0.0, -(space::S + size::VIDEO_BAR) * hidden);
    let bar = bar_hidden.map(|hidden| {
        container(Shift::new(top_bar(app, state), lift(hidden)))
            .width(Length::Fill)
            .padding(Padding {
                top: space::S,
                right: space::S,
                bottom: 0.0,
                left: space::S,
            })
            .into()
    });
    let pill_shift = if immersive {
        None
    } else if !app.fullscreen || state.pill_flash(now) {
        Some(0.0)
    } else {
        bar_hidden
    };
    let pill = pill_shift.map(|hidden| {
        container(Shift::new(pill_view(state), lift(hidden)))
            .padding(Padding {
                top: space::S + (size::VIDEO_BAR - PILL_HEIGHT) / 2.0,
                left: 2.0 * space::S,
                ..Padding::ZERO
            })
            .into()
    });
    let dim = state
        .dimmed()
        .then(|| inset(veil(ContainerClass::VideoCover(DIMMED)), reserve));
    let alert = alert_layer(app, state).map(|alert| inset(alert, reserve));
    let talking = (!immersive && app.settings.room.talking_overlay && !state.voice_only())
        .then(|| talking_view(app, state, motion))
        .flatten()
        .map(|talking| {
            container(talking)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: BELOW_BAR,
                    right: space::S + reserve,
                    bottom: space::S,
                    left: space::S,
                })
                .clip(true)
                .into()
        });
    let panel = (!immersive)
        .then(|| state.panel_drawn(now, motion))
        .flatten()
        .map(|(tab, hidden)| {
            container(Shift::new(
                side_panel(app, state, tab),
                Vector::new((size::STATS_PANEL + space::S) * hidden, 0.0),
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Right)
            .padding(Padding {
                top: BELOW_BAR,
                right: space::S,
                bottom: space::S,
                left: space::S,
            })
            .into()
        });
    let hint = match state.notice(now) {
        Some(notice) => Some(notice_view(app, notice)),
        None => state
            .pill_visible(now, app.fullscreen)
            .then(|| input_hint_view(app, state))
            .flatten(),
    };
    let bottom = match (picker_view(app, state), hint) {
        (Some(picker), Some(hint)) => Some(
            column![picker, hint]
                .spacing(space::S)
                .align_x(Alignment::Center)
                .into(),
        ),
        (picker, hint) => picker.or(hint),
    }
    .map(|content: Element<'a, Message>| {
        let right = if state.panel.is_some() && !immersive {
            size::STATS_PANEL + 2.0 * space::S
        } else {
            space::S
        };
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Bottom)
            .padding(Padding {
                right,
                ..Padding::new(space::S)
            })
            .into()
    });
    let bubbles = (!immersive && state.panel.is_none())
        .then(|| chat::bubbles(app))
        .flatten()
        .map(|bubbles| {
            container(bubbles)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Right)
                .align_y(Vertical::Bottom)
                .padding(space::S)
                .into()
        });
    let menu = bar_hidden.filter(|_| state.sound_menu).map(|hidden| {
        container(Shift::new(
            row![
                ui::fill(),
                container(coroom_ui::beak::with_beak(
                    sound_menu(state),
                    ContainerClass::Overlay,
                    size::CONTROL / 2.0,
                ))
                .padding(Padding {
                    right: size::CONTROL + GROUP_SPACING,
                    ..Padding::ZERO
                }),
                ui::reserve([bar_tail(app, state)], None),
            ]
            .spacing(space::XS),
            lift(hidden),
        ))
        .width(Length::Fill)
        .padding(Padding {
            top: space::S + size::VIDEO_BAR + space::XS - coroom_ui::tokens::beak::HEIGHT,
            right: 2.0 * space::S,
            bottom: 0.0,
            left: space::S,
        })
        .into()
    });
    stack![
        base,
        ui::slot(cover),
        ui::slot(focus),
        ui::slot(dim),
        ui::slot(talking),
        ui::slot(bar),
        ui::slot(pill),
        ui::slot(alert),
        ui::slot(panel),
        ui::slot(bottom),
        ui::slot(bubbles),
        ui::slot(menu),
    ]
    .into()
}

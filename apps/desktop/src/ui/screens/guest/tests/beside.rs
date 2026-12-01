use super::*;

#[test]
fn the_side_panel_sits_beside_the_video_unless_the_video_gets_too_narrow() {
    let mut app = watching();
    app.window = iced_core::Size::new(1180.0, 780.0);
    let state = app.guest.as_ref().expect("guest");
    assert!(!panel_beside(&app, state), "no panel, nothing to fit");
    assert_eq!(video_reserve(&app, state), 0.0);
    app.update(Message::Guest(Msg::ShowTab(Tab::Chat)));
    let state = app.guest.as_ref().expect("guest");
    assert!(panel_beside(&app, state));
    let video = app.window.width - video_left(&app) - video_reserve(&app, state);
    assert!(video >= BESIDE_MIN_VIDEO, "{video}");
    app.window = iced_core::Size::new(900.0, 780.0);
    let state = app.guest.as_ref().expect("guest");
    assert!(!panel_beside(&app, state), "over the video below 640 px");
    assert_eq!(video_reserve(&app, state), 0.0);
}

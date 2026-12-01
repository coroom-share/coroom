use super::*;

#[test]
fn the_preview_only_works_while_it_is_on_screen() {
    use crate::ui::app::Message;
    let mut app = app();
    shots::host_room(&mut app);
    assert!(app.preview_visible());
    let away = app.update(Message::Navigate(Page::Home));
    assert!(away.contains(&Effect::PreviewVisible(false)), "{away:?}");
    let back = app.update(Message::Navigate(Page::Host));
    assert!(back.contains(&Effect::PreviewVisible(true)), "{back:?}");
    assert_eq!(
        app.update(Message::WindowOccluded(true)),
        [Effect::PreviewVisible(false)]
    );
    assert_eq!(
        app.update(Message::WindowOccluded(false)),
        [Effect::PreviewVisible(true)]
    );
}

#[test]
fn home_shows_the_live_pill_only_while_sharing() {
    let mut app = app();
    assert!(live_pill(&app).is_none());
    shots::host_room(&mut app);
    assert!(app.sharing_screen());
    assert!(live_pill(&app).is_some());
    app.host.motion.live_since = None;
    assert!(live_pill(&app).is_none());
}

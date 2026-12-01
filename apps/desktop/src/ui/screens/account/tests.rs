use super::*;
use crate::ui::app::tests::app;

#[test]
fn security_details_fold_with_their_height() {
    let mut app = app();
    assert_eq!(details_shown(&app), 0.0, "folded at start");
    app.update(Message::Account(Msg::ToggleDetails));
    assert!(app.account_page.details);
    if !app.motion().is_off() {
        assert!(animating(&app), "it opens with its height");
        assert!(app.animating());
    }
    app.now += std::time::Duration::from_secs(1);
    assert_eq!(details_shown(&app), 1.0);
    assert!(!animating(&app));
    app.update(Message::Account(Msg::ToggleDetails));
    app.now += std::time::Duration::from_secs(1);
    assert_eq!(details_shown(&app), 0.0);
}

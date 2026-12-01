#[path = "common/host.rs"]
mod support;

use support::*;

#[test]
fn opening_the_account_loads_the_devices_once() {
    let mut app = app();
    app.account = Some(account());
    app.screen = Screen::Main;
    let effects = app.update(Message::Navigate(Page::Account));
    assert_eq!(effects, [Effect::LoadDevices]);
    assert!(app.settings_page.devices.is_loading());
    assert!(
        app.update(Message::Navigate(Page::Account)).is_empty(),
        "already being asked for"
    );
}

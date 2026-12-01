#[path = "common/settings.rs"]
mod support;

use support::*;

#[test]
fn every_section_renders_in_its_order() {
    let Some(mut shots) = shots() else {
        return;
    };
    let mut app = scene("16-settings-server");
    let nav = measure(shots.renderer(), &app, NAV_ID);
    let order: Vec<String> = (0..SettingsPage::ALL.len())
        .map(|i| i.to_string())
        .collect();
    assert_eq!(
        nav.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>(),
        order,
        "one entry per section"
    );
    assert!(
        nav.windows(2).all(|pair| pair[0].1.y < pair[1].1.y),
        "top to bottom: {nav:?}"
    );
    for (index, page) in SettingsPage::ALL.into_iter().enumerate() {
        let entry = nav[index].1;
        let theme = app.theme;
        let (messages, _) = shots.interact(app.view(), SIZE, &theme, &click(entry.center()));
        let chosen = messages
            .into_iter()
            .find(|message| matches!(message, Message::Settings(Msg::Page(_))));
        let Some(Message::Settings(Msg::Page(chosen))) = chosen else {
            panic!("{page:?}: clicking its entry does not choose it");
        };
        assert_eq!(chosen, page);
        app.update(Message::Settings(Msg::Page(chosen)));
        let rows = measure(shots.renderer(), &app, ROW_ID);
        assert!(
            rows.iter().any(|(name, _)| name == expected_row(page)),
            "{page:?} without {:?}: {:?}",
            expected_row(page),
            rows.iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
        );
        assert!(
            rows.iter()
                .all(|(_, bounds)| bounds.width > 0.0 && bounds.height > 0.0),
            "{page:?}: rows without size"
        );
        assert_eq!(measure(shots.renderer(), &app, NAV_ID), nav, "{page:?}");
    }
}

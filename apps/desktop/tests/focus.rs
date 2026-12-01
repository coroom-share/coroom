use coroom_desktop::ui::shots::{ShotRenderer, scenes};

const EXPECTED: &[(&str, &[&str])] = &[
    ("02-new-server", &["server-url"]),
    ("03-sign-in", &["username", "password", "device"]),
    (
        "04-create-account",
        &[
            "invite-code",
            "username",
            "display-name",
            "password",
            "password2",
            "device",
        ],
    ),
    ("05-home", &["room-code"]),
    ("07-add-friend", &["friend-name"]),
    ("16-settings-server", &["local-port"]),
];

#[test]
fn tab_reaches_every_field_in_reading_order() {
    let mut renderer = match ShotRenderer::new() {
        Ok(renderer) => renderer,
        Err(err) => {
            eprintln!("no focus order: {err}");
            return;
        }
    };
    let mut checked = 0;
    for scene in scenes()
        .into_iter()
        .filter(|scene| scene.name.ends_with("-light"))
    {
        let name = scene.name.trim_end_matches("-light").to_owned();
        let probe = renderer.focus_order(&scene.app, 0, false);
        let count = probe.ids.len();
        let order = renderer.focus_order(&scene.app, count + 1, false);
        println!("{name}: {:?}", order.ids);
        let expected: Vec<Option<usize>> = (0..count)
            .map(Some)
            .chain(std::iter::once((count > 0).then_some(0)))
            .collect();
        assert_eq!(order.visited, expected, "{name}: Tab order");
        let backwards = renderer.focus_order(&scene.app, count + 1, true);
        let expected: Vec<Option<usize>> = (0..count)
            .rev()
            .map(Some)
            .chain(std::iter::once(count.checked_sub(1)))
            .collect();
        assert_eq!(backwards.visited, expected, "{name}: Shift+Tab order");
        assert!(
            order.ids.iter().all(Option::is_some),
            "{name}: field without an id: {:?}",
            order.ids
        );
        if let Some((_, ids)) = EXPECTED.iter().find(|(scene, _)| *scene == name) {
            let found: Vec<&str> = order.ids.iter().flatten().map(String::as_str).collect();
            assert_eq!(&found, ids, "{name}");
            checked += 1;
        }
    }
    assert_eq!(checked, EXPECTED.len(), "every expected screen");
}

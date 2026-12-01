use super::*;

#[test]
fn caps_lock_is_taken_into_account() {
    let es = layout("es");
    let caps = KeyboardState {
        locked: es.mod_mask("Lock"),
        ..idle()
    };
    assert_ne!(caps.locked, 0);
    assert_eq!(
        one(es.lookup('\u{f1}', caps, nothing_held)),
        shifted(KEY_SEMICOLON)
    );
    assert_eq!(
        one(es.lookup('\u{d1}', caps, nothing_held)),
        plain(KEY_SEMICOLON)
    );
    assert_eq!(
        one(es.lookup('a', caps, nothing_held)),
        shifted(codes::KEY_A)
    );
    assert_eq!(one(es.lookup('2', caps, nothing_held)), plain(KEY_2));
    assert_eq!(
        es.lookup('\u{e1}', caps, nothing_held)
            .map(|typing| typing.strokes().to_vec()),
        Some(vec![plain(KEY_APOSTROPHE), shifted(codes::KEY_A)])
    );
}

#[test]
fn modifiers_held_by_guests_are_respected() {
    let es = layout("es");
    let shift = |key| key == codes::KEY_LEFTSHIFT;
    assert_eq!(
        one(es.lookup('\u{d1}', idle(), shift)),
        plain(KEY_SEMICOLON)
    );
    assert_eq!(es.lookup('\u{f1}', idle(), shift), None);
    let right_shift = |key| key == codes::KEY_RIGHTSHIFT;
    assert_eq!(
        one(es.lookup('\u{d1}', idle(), right_shift)),
        plain(KEY_SEMICOLON)
    );
    let ctrl = |key| key == codes::KEY_LEFTCTRL;
    assert_eq!(es.lookup('a', idle(), ctrl), None);
    let enye = |key| key == KEY_SEMICOLON;
    assert_eq!(es.lookup('\u{f1}', idle(), enye), None);
}

#[test]
fn groups_are_looked_up_separately() {
    let both = layout("us,es");
    assert_eq!(both.groups(), 2);
    assert_eq!(both.lookup('\u{f1}', idle(), nothing_held), None);
    let second = KeyboardState { group: 1, ..idle() };
    assert_eq!(
        one(both.lookup('\u{f1}', second, nothing_held)),
        plain(KEY_SEMICOLON)
    );
    let wrapped = KeyboardState { group: 3, ..idle() };
    assert_eq!(
        one(both.lookup('\u{f1}', wrapped, nothing_held)),
        plain(KEY_SEMICOLON)
    );
}

#[test]
fn the_text_format_round_trips() {
    let context = context();
    let keymap = xkb::Keymap::new_from_names(
        &context,
        "evdev",
        "pc105",
        "es",
        "",
        Some(String::new()),
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .expect("keymap");
    let text = keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
    let parsed = TextKeymap::from_string(text, Compose::Rules(RULES)).expect("the text keymap");
    assert_eq!(
        one(parsed.lookup('\u{f1}', idle(), nothing_held)),
        plain(KEY_SEMICOLON)
    );
    assert!(TextKeymap::from_string("it is not a keymap".to_owned(), Compose::None).is_err());
}

#[test]
fn the_system_compose_table_composes_accents() {
    if !std::path::Path::new("/usr/share/X11/locale/compose.dir").exists() {
        return;
    }
    let es = TextKeymap::from_names("pc105", "es", "", "", Compose::Locale("en_US.UTF-8"))
        .expect("keymap");
    assert_eq!(
        es.lookup('\u{e9}', idle(), nothing_held)
            .map(|typing| typing.strokes().to_vec()),
        Some(vec![plain(KEY_APOSTROPHE), plain(codes::KEY_E)])
    );
}

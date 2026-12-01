use super::*;

mod state;

const KEY_SEMICOLON: u16 = 39;
const KEY_APOSTROPHE: u16 = 40;
const KEY_2: u16 = 3;
const KEY_EQUAL: u16 = 13;
const KEY_U: u16 = 22;

const RULES: &str = "\
<dead_acute> <a> : \"\u{e1}\" aacute\n\
<dead_acute> <A> : \"\u{c1}\" Aacute\n\
<dead_acute> <e> : \"\u{e9}\" eacute\n\
<dead_diaeresis> <u> : \"\u{fc}\" udiaeresis\n\
<dead_diaeresis> <U> : \"\u{dc}\" Udiaeresis\n";

fn layout(name: &str) -> TextKeymap {
    TextKeymap::from_names("pc105", name, "", "", Compose::Rules(RULES)).expect("XKB layout")
}

fn idle() -> KeyboardState {
    KeyboardState::default()
}

fn nothing_held(_: u16) -> bool {
    false
}

fn one(typing: Option<Typing>) -> Stroke {
    let typing = typing.expect("it can be typed");
    assert_eq!(typing.strokes().len(), 1, "{typing:?}");
    typing.strokes()[0]
}

fn plain(key: u16) -> Stroke {
    Stroke {
        key,
        shift: None,
        level3: None,
    }
}

fn shifted(key: u16) -> Stroke {
    Stroke {
        shift: Some(codes::KEY_LEFTSHIFT),
        ..plain(key)
    }
}

#[test]
fn spanish_has_its_own_key_for_enye() {
    let es = layout("es");
    assert_eq!(
        one(es.lookup('\u{f1}', idle(), nothing_held)),
        plain(KEY_SEMICOLON)
    );
    assert_eq!(
        one(es.lookup('\u{d1}', idle(), nothing_held)),
        shifted(KEY_SEMICOLON)
    );
}

#[test]
fn spanish_types_the_at_sign_and_the_euro_with_altgr() {
    let es = layout("es");
    let altgr = |key| Stroke {
        level3: Some(codes::KEY_RIGHTALT),
        ..plain(key)
    };
    assert_eq!(one(es.lookup('@', idle(), nothing_held)), altgr(KEY_2));
    assert_eq!(
        one(es.lookup('€', idle(), nothing_held)),
        altgr(codes::KEY_E)
    );
    let held = |key| key == codes::KEY_RIGHTALT;
    assert_eq!(one(es.lookup('@', idle(), held)), plain(KEY_2));
}

#[test]
fn us_has_no_enye_but_has_plain_letters() {
    let us = layout("us");
    assert_eq!(us.lookup('\u{f1}', idle(), nothing_held), None);
    assert_eq!(us.lookup('😀', idle(), nothing_held), None);
    assert_eq!(
        one(us.lookup('a', idle(), nothing_held)),
        plain(codes::KEY_A)
    );
    assert_eq!(
        one(us.lookup('A', idle(), nothing_held)),
        shifted(codes::KEY_A)
    );
    assert_eq!(
        one(us.lookup('+', idle(), nothing_held)),
        shifted(KEY_EQUAL)
    );
}

#[test]
fn accents_are_typed_with_the_dead_key() {
    let es = layout("es");
    let strokes = |ch| {
        es.lookup(ch, idle(), nothing_held)
            .map(|typing| typing.strokes().to_vec())
    };
    assert_eq!(
        strokes('\u{e1}'),
        Some(vec![plain(KEY_APOSTROPHE), plain(codes::KEY_A)])
    );
    assert_eq!(
        strokes('\u{c1}'),
        Some(vec![plain(KEY_APOSTROPHE), shifted(codes::KEY_A)])
    );
    assert_eq!(
        strokes('\u{fc}'),
        Some(vec![shifted(KEY_APOSTROPHE), plain(KEY_U)])
    );
    assert_eq!(
        strokes('\u{dc}'),
        Some(vec![shifted(KEY_APOSTROPHE), shifted(KEY_U)])
    );
    let latam = layout("latam");
    let typing = latam
        .lookup('\u{e9}', idle(), nothing_held)
        .expect("\u{e9} in latam");
    assert_eq!(typing.strokes().len(), 2);
    assert_eq!(typing.strokes()[1], plain(codes::KEY_E));
    assert_eq!(strokes('\u{f3}'), None);
    assert_eq!(layout("us").lookup('\u{e1}', idle(), nothing_held), None);
    let bare = TextKeymap::from_names("pc105", "es", "", "", Compose::None).expect("keymap");
    assert_eq!(bare.lookup('\u{e1}', idle(), nothing_held), None);
}

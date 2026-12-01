use super::*;

#[test]
fn desktop_font_descriptions_give_their_family() {
    assert_eq!(family_of("Cantarell 11"), "Cantarell");
    assert_eq!(family_of("Adwaita Sans 11"), "Adwaita Sans");
    assert_eq!(family_of("Noto Sans,10,-1,5,50,0,0,0,0,0"), "Noto Sans");
    assert_eq!(family_of("Inter"), "Inter");
    assert_eq!(family_of(""), "");
}

#[test]
fn cap_drop_has_the_sign_of_where_the_capitals_fall() {
    assert!(cap_drop_of(1984.0, -494.0, 1490.0, 2048).abs() < 1e-6);
    let free_sans = cap_drop_of(900.0, -300.0, 729.0, 1000);
    assert!((free_sans + 0.0645).abs() < 1e-4, "{free_sans}");
    assert!(cap_drop_of(2210.0, -514.0, 1434.0, 2048) > 0.05);
    assert_eq!(cap_drop_of(1.0, -1.0, 1.0, 0), 0.0);
}

#[test]
fn the_embedded_font_is_always_available() {
    assert!(INTER_REGULAR.len() > 10_000 && INTER_SEMIBOLD.len() > 10_000);
    let fonts = Fonts::detect(Some("A Font That Does Not Exist 12"));
    assert!(!fonts.family.is_empty());
    if fonts.family == EMBEDDED_FAMILY {
        assert!(cap_drop().abs() < 0.001, "Inter: {}", cap_drop());
    }
    assert!(
        cap_drop().abs() < 0.08,
        "a reasonable deviation: {}",
        cap_drop()
    );
    assert_eq!(SEMIBOLD.weight, Weight::Semibold);
    assert!(Fonts::default().is_embedded());
}

#[test]
fn inter_semibold_is_the_embedded_semibold() {
    use cosmic_text::fontdb::{Family, Query, Source, Stretch, Style, Weight as DbWeight};
    Fonts::detect(Some("Inter 11"));
    let mut fonts = iced_widget::graphics::text::font_system()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let db = fonts.raw().db();
    for (weight, name) in [
        (DbWeight::SEMIBOLD, "Inter-SemiBold"),
        (DbWeight::NORMAL, "Inter-Regular"),
    ] {
        let query = Query {
            families: &[Family::Name(EMBEDDED_FAMILY)],
            weight,
            stretch: Stretch::Normal,
            style: Style::Normal,
        };
        let face = db.query(&query).and_then(|id| db.face(id)).expect("Inter");
        assert_eq!(face.post_script_name, name);
        assert_eq!(face.weight, weight);
        assert!(matches!(face.source, Source::Binary(_)), "{name} embedded");
    }
}

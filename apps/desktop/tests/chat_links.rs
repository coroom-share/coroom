use coroom_desktop::ui::screens::chat::{emphasize, link_target, segments};

#[test]
fn links_are_detected() {
    let text = "Guide: coroom.example.com/guia, and (https://coroom.example.com/x?y=1). Not: 3.5, \
                ana@example.com, 7KQ2-MA, Mr.Ana";
    let links: Vec<(&str, String)> = segments(text)
        .into_iter()
        .filter_map(|(piece, link)| link.map(|url| (piece, url)))
        .collect();
    assert_eq!(
        links,
        [
            (
                "coroom.example.com/guia",
                "https://coroom.example.com/guia".to_owned()
            ),
            (
                "https://coroom.example.com/x?y=1",
                "https://coroom.example.com/x?y=1".to_owned()
            ),
        ]
    );
    let joined: String = segments(text).into_iter().map(|(piece, _)| piece).collect();
    assert_eq!(joined, text, "the pieces rebuild the text");
    assert_eq!(
        link_target("example.com"),
        Some("https://example.com".into())
    );
    assert_eq!(link_target("file.txt"), None);
    assert_eq!(
        link_target("http://192.0.2.10:8443/a"),
        Some("http://192.0.2.10:8443/a".into())
    );
}

#[test]
fn emphasis_marks_the_values() {
    assert_eq!(
        emphasize("Bea gave you keyboard and mouse", &["keyboard and mouse"]),
        [
            ("Bea gave you ".to_owned(), false),
            ("keyboard and mouse".to_owned(), true)
        ]
    );
}

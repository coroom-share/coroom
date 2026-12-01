use coroom_ui::icon::Icon;
use coroom_ui::tag::When;
use coroom_ui::theme::Tone;

#[test]
fn every_icon_is_a_lucide_svg() {
    for icon in Icon::ALL {
        let text = std::str::from_utf8(icon.svg()).expect("UTF-8");
        assert!(text.contains("<svg"), "{}", icon.name());
        assert!(text.contains("currentColor"), "{} is tinted", icon.name());
    }
    assert!(Icon::ALL.len() >= 50);
}

#[test]
fn live_is_green_and_later_is_grey() {
    assert_eq!(When::Live.tone(), Tone::Success);
    assert_eq!(When::Later.tone(), Tone::Neutral);
}

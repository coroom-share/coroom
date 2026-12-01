use std::collections::HashSet;

use coroom_ui::theme::{
    AA, Accent, BLACK, Mode, Palette, Rgb, SEATS, Tone, WHITE, button_background, contrast,
    soft_fill,
};

#[test]
fn hex_round_trips() {
    assert_eq!(Rgb::parse_hex("#3584e4"), Some(Rgb::new(0x35, 0x84, 0xe4)));
    assert_eq!(
        Rgb::parse_hex("3584E4").map(Rgb::to_hex).as_deref(),
        Some("#3584e4")
    );
    assert_eq!(Rgb::parse_hex("#35"), None);
    assert_eq!(Rgb::from_unit(1.0, 0.0, 2.0), Rgb::new(255, 0, 255));
}

#[test]
fn contrast_matches_the_wcag_examples() {
    assert!((contrast(WHITE, BLACK) - 21.0).abs() < 0.01);
    assert!((contrast(WHITE, WHITE) - 1.0).abs() < 0.001);
    assert!((contrast(Rgb::new(0x76, 0x76, 0x76), WHITE) - 4.54).abs() < 0.02);
}

#[test]
fn accents_round_trip_their_keys() {
    for accent in Accent::NAMED {
        assert_eq!(Accent::from_key(&accent.key()), Some(accent));
    }
    assert_eq!(Accent::from_key("teal"), Some(Accent::Teal));
    assert_eq!(Accent::from_key("#3584e4"), Some(Accent::Blue));
    let custom = Accent::from_key("#123456").expect("custom");
    assert_eq!(custom, Accent::Custom(Rgb::new(0x12, 0x34, 0x56)));
    assert_eq!(Accent::from_key(&custom.key()), Some(custom));
    assert_eq!(Accent::from_key("fuchsia"), None);
}

#[test]
fn every_tone_has_its_colours_and_live_is_not_the_error() {
    for mode in [Mode::Light, Mode::Dark] {
        let palette = Palette::new(mode, Accent::default());
        assert_eq!(palette.tone(Tone::Live), palette.live);
        assert_eq!(palette.tone(Tone::Error), palette.error);
        assert_ne!(palette.live.solid, palette.error.solid, "{mode:?}");
        let solids: HashSet<_> = Tone::ALL
            .iter()
            .map(|tone| palette.tone(*tone).solid)
            .collect();
        assert_eq!(
            solids.len(),
            Tone::ALL.len(),
            "{mode:?}: one colour per tone"
        );
    }
}

#[test]
fn a_soft_fill_backs_off_until_the_text_reads() {
    let text = Rgb::new(0x20, 0x20, 0x20);
    let surface = Rgb::new(0xee, 0xee, 0xee);
    let light = Rgb::new(0x80, 0xb0, 0xff);
    assert_eq!(
        soft_fill(surface, light, 0.2, text),
        surface.mix(light, 0.2)
    );
    let fill = soft_fill(surface, BLACK, 0.9, text);
    assert!(contrast(text, fill) >= AA);
    assert_ne!(fill, surface.mix(BLACK, 0.9));
    assert_eq!(soft_fill(text, BLACK, 0.5, text), text);
}

#[test]
fn seat_colours_share_their_luminance_and_carry_white_initials() {
    let (darkest, lightest) = SEATS.iter().fold((1.0_f32, 0.0_f32), |(low, high), seat| {
        (low.min(seat.luminance()), high.max(seat.luminance()))
    });
    assert!(
        lightest - darkest < 0.04,
        "seats weigh the same: {darkest:.3} to {lightest:.3}"
    );
    for seat in SEATS {
        let filled = button_background(seat);
        assert_eq!(filled.background, seat, "{}: unadjusted", seat.to_hex());
        assert_eq!(filled.text, WHITE, "{}", seat.to_hex());
    }
    let distinct: HashSet<_> = SEATS.iter().collect();
    assert_eq!(distinct.len(), SEATS.len());
}

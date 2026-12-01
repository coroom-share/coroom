use coroom_ui::tokens::{sign, ticket as perforation};
use coroom_ui::widget::{CodeSize, code_groups, code_width, ellipsize, initials, perforation_dots};

#[test]
fn initials_take_two_words() {
    assert_eq!(initials("Ana García"), "AG");
    assert_eq!(initials("bea"), "B");
    assert_eq!(initials("  "), "?");
    assert_eq!(initials("Carla de la Vega"), "CD");
}

#[test]
fn codes_are_grouped_by_three() {
    assert_eq!(code_groups("K7Q2MZ"), ["K7Q", "2MZ"]);
    assert_eq!(code_groups("k7q 2mz"), ["K7Q", "2MZ"]);
    assert_eq!(code_groups(" K7Q-2MZ "), ["K7Q", "2MZ"]);
    assert_eq!(code_groups("ABCDEFG"), ["ABC", "DEF", "G"]);
    assert_eq!(code_groups("AB"), ["AB"]);
    assert!(code_groups("").is_empty());
    assert!(code_groups(" - ").is_empty());
}

#[test]
fn a_code_is_as_wide_as_its_cells_and_gaps() {
    let large = sign::LARGE;
    assert_eq!(
        code_width(6, CodeSize::Large),
        6.0 * large.width + 4.0 * large.gap + large.group_gap
    );
    let small = sign::SMALL;
    assert_eq!(
        code_width(6, CodeSize::Small),
        6.0 * small.width + 4.0 * small.gap + small.group_gap
    );
    assert_eq!(code_width(0, CodeSize::Large), 0.0);
    assert_eq!(code_width(1, CodeSize::Large), large.width);
    assert_eq!(
        code_width(7, CodeSize::Large),
        7.0 * large.width + 4.0 * large.gap + 2.0 * large.group_gap
    );
    assert_eq!(CodeSize::default().cell(), sign::LARGE);
    assert_eq!(CodeSize::Small.cell(), sign::SMALL);
}

#[test]
fn the_perforation_is_whole_dots_evenly_spaced_and_centred() {
    assert!(perforation_dots(0.0).is_empty());
    assert!(perforation_dots(1.0).is_empty());
    assert_eq!(perforation_dots(perforation::DOT), [0.0]);
    for height in [7.0_f32, 24.0, 40.0, 52.5, 81.0, 200.0] {
        let dots = perforation_dots(height);
        assert!(!dots.is_empty());
        let first = dots[0];
        let last = dots[dots.len() - 1] + perforation::DOT;
        assert!(first >= 0.0 && last <= height, "{height}: {dots:?}");
        assert!(
            dots.windows(2)
                .all(|pair| pair[1] - pair[0] == perforation::PITCH),
            "{height}"
        );
        assert!((first - (height - last)).abs() <= 1.0, "{height}: {dots:?}");
        assert!(last + perforation::PITCH > height, "{height}");
    }
}

#[test]
fn ellipsize_cuts_long_text_only() {
    assert_eq!(ellipsize("Juego", 10), "Juego");
    assert_eq!(
        ellipsize("Fatal Fury: City of the Wolves", 12),
        "Fatal Fury:…"
    );
    assert_eq!(ellipsize("ñandú ñandú", 6), "ñandú…");
}

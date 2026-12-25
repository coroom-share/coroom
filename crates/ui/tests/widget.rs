use coroom_ui::tokens::{sign, ticket as perforation};
use coroom_ui::widget::{
    CodeSize, RING, code_groups, code_width, dashed_outline, ellipsize, initials, perforation_dots,
    ring_arc, ring_step,
};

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
fn the_ring_goes_clockwise_from_the_top_and_closes_at_the_end() {
    assert_eq!(
        [-1.0, 0.0, 0.504, 1.0, 7.0].map(ring_step),
        [0, 0, 50, 100, 100]
    );
    let end = |step: usize| ring_arc(step);
    assert!(end(25).contains("0 0 1 38.000 20.000"), "{}", end(25));
    assert!(end(50).contains("0 0 1 20.000 38.000"), "{}", end(50));
    assert!(end(75).contains("0 1 1 2.000 20.000"), "{}", end(75));
    assert!(end(100).contains("<circle"), "{}", end(100));
    assert!(end(25).contains(&format!("0 0 {RING} {RING}")));
}

#[test]
fn the_dashed_outline_stays_inside_its_box() {
    let outline = dashed_outline(300.0, 200.0);
    assert!(
        outline.contains("width=\"300\" height=\"200\""),
        "{outline}"
    );
    assert!(outline.contains("x=\"1\" y=\"1\" width=\"298\" height=\"198\" rx=\"11\""));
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

use coroom_ui::theme::{AA, Accent, Mode, Palette, Rgb, SEATS, contrast};

use crate::palettes;

fn saturation(color: Rgb) -> f32 {
    let channels = [color.r, color.g, color.b];
    let max = f32::from(*channels.iter().max().expect("channels"));
    let min = f32::from(*channels.iter().min().expect("channels"));
    if max == 0.0 { 0.0 } else { (max - min) / max }
}

#[test]
fn the_neutrals_take_the_accent_and_the_rail_takes_the_most() {
    let light = Palette::new(Mode::Light, Accent::Blue);
    let dark = Palette::new(Mode::Dark, Accent::Blue);
    assert_eq!(Accent::Blue.rgb().to_hex(), "#3584e4");
    assert_eq!(light.window.to_hex(), "#f1f4f7");
    assert_eq!(light.sidebar.to_hex(), "#dae2ed");
    assert_eq!(light.card.to_hex(), "#ffffff");
    assert_eq!(light.selected.to_hex(), "#c0d3ec");
    assert_eq!(light.text.to_hex(), "#20252e");
    assert_eq!(dark.window.to_hex(), "#171c24");
    assert_eq!(dark.sidebar.to_hex(), "#0d141d");
    assert_eq!(dark.card.to_hex(), "#252a31");
    assert_eq!(dark.selected.to_hex(), "#172f4d");
    assert_eq!(dark.text.to_hex(), "#f1f3f7");
    assert!(contrast(light.on_accent, light.accent_bg) >= AA);
    assert_ne!(light.accent_bg, Accent::Blue.rgb());

    for accent in Accent::NAMED {
        for mode in [Mode::Light, Mode::Dark] {
            let p = Palette::new(mode, accent);
            let what = format!("{mode:?} {accent:?}");
            for (name, plane) in [
                ("window", p.window),
                ("rail", p.sidebar),
                ("border", p.border),
                ("button", p.button),
                ("text", p.text),
            ] {
                assert!(
                    saturation(plane) > 0.0,
                    "{what}: {name} {} is grey",
                    plane.to_hex()
                );
            }
            assert!(
                saturation(p.sidebar) > saturation(p.window),
                "{what}: the rail ({}) carries more accent than the window ({})",
                p.sidebar.to_hex(),
                p.window.to_hex()
            );
            assert!(
                p.sidebar.luminance() < p.window.luminance(),
                "{what}: rail {} and window {}",
                p.sidebar.to_hex(),
                p.window.to_hex()
            );
            assert!(
                contrast(p.sidebar, p.window) >= 1.05,
                "{what}: the rail stands out"
            );
            assert!(
                saturation(p.selected) > saturation(p.sidebar),
                "{what}: selection {} on rail {}",
                p.selected.to_hex(),
                p.sidebar.to_hex()
            );
            assert!(
                contrast(p.selected, p.sidebar) >= 1.1,
                "{what}: the selection shows"
            );
            assert!(p.card.luminance() > p.window.luminance(), "{what}");
            assert!(p.dialog.luminance() >= p.card.luminance(), "{what}");
            let fillet = contrast(p.border, p.card);
            assert!((1.15..=1.6).contains(&fillet), "{what}: fillet {fillet:.2}");
            assert_eq!(p.overlay, Palette::new(Mode::Dark, accent).window, "{what}");
        }
    }
}

#[test]
fn the_selection_shows_with_any_accent() {
    for p in palettes() {
        let ratio = contrast(p.selected, p.sidebar);
        assert!(
            ratio >= 1.08,
            "{:?} {:?}: selection {} on rail {} = {ratio:.2}",
            p.mode,
            p.accent,
            p.selected.to_hex(),
            p.sidebar.to_hex()
        );
        assert!(
            p.sidebar.luminance() < p.window.luminance(),
            "{:?} {:?}: the rail is darker than the window",
            p.mode,
            p.accent
        );
    }
}

#[test]
fn the_state_lamps_are_told_apart() {
    for mode in [Mode::Light, Mode::Dark] {
        let p = Palette::new(mode, Accent::Blue);
        let lamps = [
            p.success.solid,
            p.warning.solid,
            p.error.solid,
            p.live.solid,
        ];
        for (index, a) in lamps.iter().enumerate() {
            for b in &lamps[index + 1..] {
                let distance = (i32::from(a.r) - i32::from(b.r)).abs()
                    + (i32::from(a.g) - i32::from(b.g)).abs()
                    + (i32::from(a.b) - i32::from(b.b)).abs();
                assert!(
                    distance >= 24,
                    "{mode:?}: {} and {}",
                    a.to_hex(),
                    b.to_hex()
                );
            }
        }
        assert!(p.success.solid.g > p.success.solid.r && p.success.solid.g > p.success.solid.b);
        assert!(p.warning.solid.r > p.warning.solid.g && p.warning.solid.g > p.warning.solid.b);
        assert!(p.live.solid.r > p.live.solid.g && p.live.solid.g >= p.live.solid.b);
        assert!(
            p.error.solid.b > p.error.solid.g,
            "{mode:?}: the error is crimson"
        );
    }
}

#[test]
fn seats_keep_one_colour_per_person_in_both_modes() {
    let light = Palette::new(Mode::Light, Accent::Blue);
    let dark = Palette::new(Mode::Dark, Accent::Red);
    for name in ["Ana", "Bea", "Carla", "Dani"] {
        assert_eq!(light.avatar(name), dark.avatar(name), "{name}");
        assert!(SEATS.contains(&light.avatar(name).0), "{name}");
    }
}

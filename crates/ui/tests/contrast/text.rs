use coroom_ui::theme::{AA, Palette, Rgb, Tone};

use crate::{check, over, palettes, surfaces};

fn readable(failures: &mut Vec<String>, p: &Palette, name: &str, bg: Rgb) {
    check(failures, p, &format!("text/{name}"), p.text, bg, AA);
    check(
        failures,
        p,
        &format!("secondary/{name}"),
        p.text_secondary,
        bg,
        AA,
    );
    check(
        failures,
        p,
        &format!("accent/{name}"),
        p.accent_text,
        bg,
        AA,
    );
    for tone in Tone::ALL {
        check(
            failures,
            p,
            &format!("{tone:?}/{name}"),
            p.tone(tone).text,
            bg,
            AA,
        );
    }
}

fn planes_and_veils(failures: &mut Vec<String>, p: &Palette) {
    for (name, bg) in [
        ("window", p.window),
        ("card", p.card),
        ("sidebar", p.sidebar),
        ("dialog", p.dialog),
    ] {
        readable(failures, p, name, bg);
    }
    let veiled = |bg: Rgb| over(p.state, p.hover_alpha, bg);
    for (name, bg) in [
        ("rail selection", p.selected),
        ("accent fill", p.highlight),
        ("hovered window", veiled(p.window)),
        ("hovered card", veiled(p.card)),
        ("hovered rail", veiled(p.sidebar)),
    ] {
        readable(failures, p, name, bg);
    }
    for (name, bg) in [("window", p.window), ("card", p.card), ("rail", p.sidebar)] {
        check(
            failures,
            p,
            &format!("text/{name} pressed"),
            p.text,
            over(p.state, p.pressed_alpha, bg),
            AA,
        );
    }
}

#[test]
fn every_text_reads_with_aa_on_its_backgrounds() {
    let mut failures = Vec::new();
    for p in palettes() {
        planes_and_veils(&mut failures, &p);
        surfaces::controls(&mut failures, &p);
        surfaces::overlays(&mut failures, &p);
        surfaces::graphics(&mut failures, &p);
    }
    assert!(
        failures.is_empty(),
        "{} combinations without AA contrast:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

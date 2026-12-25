use coroom_ui::theme::{Accent, Mode, Palette, Rgb, WHITE, contrast};
use iced_core::{Background, Color};

mod choices;
mod controls;
mod fields;
mod icons;
mod pictures;
mod planes;
mod surfaces;
mod switches;
mod text;
mod tracks;

fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 {
        0..60 => (c, x, 0.0),
        60..120 => (x, c, 0.0),
        120..180 => (0.0, c, x),
        180..240 => (0.0, x, c),
        240..300 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Rgb::from_unit(f64::from(r + m), f64::from(g + m), f64::from(b + m))
}

fn accents() -> Vec<Accent> {
    let mut out = Accent::NAMED.to_vec();
    for step in 0..24 {
        for (s, l) in [(0.8, 0.3), (0.7, 0.5), (0.9, 0.7), (0.3, 0.55)] {
            out.push(Accent::Custom(hsl(step as f32 * 15.0, s, l)));
        }
    }
    out.extend([
        Accent::Custom(WHITE),
        Accent::Custom(Rgb::new(0, 0, 0)),
        Accent::Custom(Rgb::new(0x80, 0x80, 0x80)),
    ]);
    out
}

fn palettes() -> Vec<Palette> {
    accents()
        .into_iter()
        .flat_map(|accent| {
            [
                Palette::new(Mode::Light, accent),
                Palette::new(Mode::Dark, accent),
            ]
        })
        .collect()
}

fn check(failures: &mut Vec<String>, palette: &Palette, what: &str, fg: Rgb, bg: Rgb, min: f32) {
    let ratio = contrast(fg, bg);
    if ratio < min {
        failures.push(format!(
            "{:?} {:?}: {what}: {} on {} = {ratio:.2} < {min}",
            palette.mode,
            palette.accent,
            fg.to_hex(),
            bg.to_hex()
        ));
    }
}

fn over(color: Rgb, alpha: f32, under: Rgb) -> Rgb {
    under.mix(color, alpha)
}

fn flat(color: Color, under: Rgb) -> Rgb {
    let opaque = Rgb::from_unit(f64::from(color.r), f64::from(color.g), f64::from(color.b));
    under.mix(opaque, color.a)
}

fn fill(background: Background, under: Rgb) -> Rgb {
    match background {
        Background::Color(color) => flat(color, under),
        Background::Gradient(_) => panic!("coroom styles carry no gradients"),
    }
}

fn planes(p: &Palette) -> [(&'static str, Rgb); 3] {
    [("card", p.card), ("window", p.window), ("dialog", p.dialog)]
}

fn videos(p: &Palette) -> [(&'static str, Rgb); 2] {
    [("white video", WHITE), ("black video", p.video_backdrop)]
}

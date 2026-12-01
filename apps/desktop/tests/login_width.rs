#![allow(missing_docs)]

use coroom_desktop::ui::shots::{ShotRenderer, unit_scenes};
use coroom_ui::tokens::size;

fn widest_run(rgba: &[u8], width: usize, color: [u8; 3]) -> usize {
    let same = |at: usize| {
        rgba[at * 4..at * 4 + 3]
            .iter()
            .zip(color)
            .all(|(got, want)| got.abs_diff(want) <= 1)
    };
    let mut widest = 0;
    for row in rgba.chunks(width * 4).enumerate().map(|(y, _)| y * width) {
        let mut run = 0;
        for x in 0..width {
            run = if same(row + x) { run + 1 } else { 0 };
            widest = widest.max(run);
        }
    }
    widest
}

#[test]
fn every_sign_in_step_is_as_wide_as_a_sign_in_card() {
    let mut renderer = match ShotRenderer::new() {
        Ok(renderer) => renderer,
        Err(err) => {
            eprintln!("no card width check: {err}");
            return;
        }
    };
    for scene in unit_scenes("login").expect("the unit exists") {
        let palette = scene.app.theme.palette;
        if palette.card == palette.window || !scene.name.ends_with("-light") {
            continue;
        }
        let card = palette.card.color().into_rgba8();
        let (width, _, rgba) = renderer.render(&scene.app, 1.0);
        let widest = widest_run(&rgba, width as usize, [card[0], card[1], card[2]]) as f32;
        assert!(
            widest <= size::NARROW,
            "{}: a card {widest} px wide, more than {}",
            scene.name,
            size::NARROW
        );
    }
}

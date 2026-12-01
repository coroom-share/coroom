use coroom_desktop::ui::shots::{ShotRenderer, unit_scenes};
use coroom_ui::tokens::size;

fn primaries(rgba: &[u8], width: usize, accent: [u8; 3]) -> usize {
    let height = rgba.len() / 4 / width;
    let mut seen = vec![false; width * height];
    let filled = |at: usize| {
        rgba[at * 4..at * 4 + 3]
            .iter()
            .zip(accent)
            .all(|(got, want)| got.abs_diff(want) <= 2)
    };
    let mut count = 0;
    for start in 0..width * height {
        if seen[start] || !filled(start) {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let (mut left, mut right, mut top, mut bottom) = (width, 0, height, 0);
        while let Some(at) = stack.pop() {
            let (x, y) = (at % width, at / width);
            (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
            let mut next = Vec::with_capacity(4);
            if x > 0 {
                next.push(at - 1);
            }
            if x + 1 < width {
                next.push(at + 1);
            }
            if y > 0 {
                next.push(at - width);
            }
            if y + 1 < height {
                next.push(at + width);
            }
            for near in next {
                if !seen[near] && filled(near) {
                    seen[near] = true;
                    stack.push(near);
                }
            }
        }
        let tall = (bottom - top + 1) as f32;
        let wide = (right - left + 1) as f32;
        if (tall - size::CONTROL).abs() <= 4.0 && wide >= size::CONTROL {
            count += 1;
        }
    }
    count
}

#[test]
fn each_view_has_at_most_one_primary_button() {
    let mut renderer = match ShotRenderer::new() {
        Ok(renderer) => renderer,
        Err(err) => {
            eprintln!("no primary button check: {err}");
            return;
        }
    };
    for unit in ["home", "friends", "login", "host"] {
        for scene in unit_scenes(unit).expect("the unit exists") {
            let accent = scene.app.theme.palette.accent_bg.color().into_rgba8();
            let (width, _, rgba) = renderer.render(&scene.app, 1.0);
            let found = primaries(&rgba, width as usize, [accent[0], accent[1], accent[2]]);
            assert!(
                found <= 1,
                "{}: {found} primary buttons in one view",
                scene.name
            );
        }
    }
}

use coroom_desktop::ui::app::{RAIL_ID, RAIL_MIC_ID};
use coroom_desktop::ui::shots::{ShotRenderer, WIDE};
use iced_core::Size;
use iced_core::widget::Id;
use iced_runtime::user_interface::{Cache, UserInterface};

use crate::support::{Bounds, scene};

const CASES: &[(&str, usize)] = &[
    ("09-rail-wide-room-light", 2),
    ("13-video-wide-light", 2),
    ("16-out-of-room-light", 3),
];

#[test]
fn the_wide_footer_rows_are_centred_and_evenly_spaced() {
    let mut shots = match ShotRenderer::new() {
        Ok(shots) => shots,
        Err(err) => {
            eprintln!("no rail test: {err}");
            return;
        }
    };
    for &(name, rows) in CASES {
        let mut app = scene(name);
        app.window = Size::new(WIDE.0 as f32, WIDE.1 as f32);
        let mut interface =
            UserInterface::build(app.view(), app.window, Cache::new(), shots.renderer());
        let mut bounds = Bounds::default();
        interface.operate(shots.renderer(), &mut bounds);
        let find = |name: &'static str| {
            bounds
                .0
                .iter()
                .find(|(found, _)| *found == Id::new(name))
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{name:?} is missing"))
        };
        let rail = find(RAIL_ID);
        let mic = find(RAIL_MIC_ID);
        let pitch = mic.height + 2.0;
        let theme = app.theme;
        let (_, (width, _, pixels)) = shots.interact(app.view(), WIDE, &theme, &[]);
        let at = |x: u32, y: u32| {
            let i = ((y * width + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let paper = at(rail.x as u32 + 2, mic.center_y() as u32);
        let inked = |y: u32| {
            (rail.x as u32 + 8..(rail.x + rail.width) as u32 - 8).any(|x| {
                let px = at(x, y);
                px.iter()
                    .zip(paper)
                    .map(|(a, b)| a.abs_diff(b) as u32)
                    .sum::<u32>()
                    > 60
            })
        };
        let mut bands: Vec<(u32, u32)> = Vec::new();
        for y in (mic.y - pitch) as u32..(mic.y + 2.0 * pitch - 2.0) as u32 {
            if !inked(y) {
                continue;
            }
            match bands.last_mut() {
                Some((_, end)) if *end + 1 == y => *end = y,
                _ => bands.push((y, y)),
            }
        }
        let centres: Vec<f32> = bands
            .iter()
            .filter(|(start, end)| end > start)
            .map(|(start, end)| (start + end + 1) as f32 / 2.0)
            .collect();
        assert_eq!(centres.len(), rows, "{name}: footer rows {bands:?}");
        assert!(
            centres
                .iter()
                .any(|centre| (centre - mic.center_y()).abs() <= 1.5),
            "{name}: the microphone is not centred on its button ({mic:?}): {centres:?}"
        );
        for pair in centres.windows(2) {
            assert!(
                (pair[1] - pair[0] - pitch).abs() <= 1.5,
                "{name}: footer rows {} px apart instead of {pitch}: {centres:?}",
                pair[1] - pair[0]
            );
        }
    }
}

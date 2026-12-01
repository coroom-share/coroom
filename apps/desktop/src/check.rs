use std::collections::HashSet;
use std::path::Path;

use crate::ui::shots::{NARROW, SIZE, ShotRenderer, UNITS, WIDE, unit_scenes};

pub const MIN_COLORS: usize = 40;

pub fn units() -> &'static [&'static str] {
    &UNITS
}

pub fn run(units: &[String], shots_dir: Option<&Path>) -> Result<Vec<String>, String> {
    if units.is_empty() {
        return Err(format!(
            "name at least one unit: {} (`coroom --check --list`)",
            UNITS.join(", ")
        ));
    }
    let scenes = units
        .iter()
        .map(|unit| {
            unit_scenes(unit)
                .map(|scenes| (unit, scenes))
                .ok_or_else(|| format!("unknown unit '{unit}': {}", UNITS.join(", ")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut renderer = ShotRenderer::new().map_err(|err| format!("no graphics adapter: {err}"))?;
    if let Some(dir) = shots_dir {
        std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    }
    let mut lines = Vec::new();
    let mut failures = Vec::new();
    for (unit, scenes) in scenes {
        for scene in &scenes {
            let (width, height, rgba) = renderer.render_scrolled(&scene.app, 1.0, scene.scroll);
            if let Err(err) = check_frame(width, height, &rgba) {
                failures.push(format!("{}: {err}", scene.name));
            }
            if let Some(dir) = shots_dir {
                write_png(
                    &dir.join(format!("{}.png", scene.name)),
                    width,
                    height,
                    &rgba,
                )?;
            }
        }
        lines.push(format!("{unit}: {} scenes drawn", scenes.len()));
    }
    if failures.is_empty() {
        Ok(lines)
    } else {
        Err(failures.join("\n"))
    }
}

pub fn check_frame(width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if ![SIZE, NARROW, WIDE].contains(&(width, height)) {
        return Err(format!("unexpected window size {width}×{height}"));
    }
    if rgba.len() != (width * height * 4) as usize {
        return Err(format!("{} bytes for {width}×{height}", rgba.len()));
    }
    let colors = distinct_colors(rgba);
    if colors <= MIN_COLORS {
        return Err(format!("looks empty ({colors} colours)"));
    }
    Ok(())
}

pub fn distinct_colors(rgba: &[u8]) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .step_by(7)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect::<HashSet<_>>()
        .len()
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    image::save_buffer(path, rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|err| format!("{}: {err}", path.display()))
}

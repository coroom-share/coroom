use std::borrow::Cow;

use moxcms::{ColorProfile, Layout, TransformOptions};

use super::raster::Raster;

const STEPS: [u8; 6] = [0, 51, 102, 153, 204, 255];

const SAME: u8 = 2;

pub(super) fn to_srgb(raster: &Raster<'_>, profile: &[u8]) -> Option<Raster<'static>> {
    let profile = ColorProfile::new_from_slice(profile).ok()?;
    let convert = |layout, from: &[u8]| {
        let options = TransformOptions::default();
        let srgb = ColorProfile::new_srgb();
        let transform = profile.create_transform_8bit(layout, &srgb, layout, options);
        let mut to = vec![0; from.len()];
        transform.ok()?.transform(from, &mut to).ok()?;
        Some(to)
    };
    let samples: Vec<u8> = STEPS
        .iter()
        .flat_map(|&r| STEPS.iter().map(move |&g| (r, g)))
        .flat_map(|(r, g)| STEPS.iter().flat_map(move |&b| [r, g, b]))
        .collect();
    let converted = convert(Layout::Rgb, &samples)?;
    if samples
        .iter()
        .zip(&converted)
        .all(|(a, b)| a.abs_diff(*b) <= SAME)
    {
        return None;
    }
    let layout = if raster.alpha {
        Layout::Rgba
    } else {
        Layout::Rgb
    };
    Some(Raster {
        data: Cow::Owned(convert(layout, &raster.data)?),
        ..*raster
    })
}

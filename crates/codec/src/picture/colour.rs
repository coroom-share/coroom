use std::borrow::Cow;

use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};

use super::raster::Raster;

const SAME: u8 = 2;

pub(super) fn to_srgb(
    raster: &Raster<'_>,
    profile: &[u8],
    in_colour: bool,
) -> Option<Raster<'static>> {
    let profile = ColorProfile::new_from_slice(profile).ok()?;
    let grey = profile.color_space == DataColorSpace::Gray;
    if grey && in_colour {
        return None;
    }
    let convert = |from: &[u8], layout, to| {
        let options = TransformOptions::default();
        let srgb = ColorProfile::new_srgb();
        let transform = profile.create_transform_8bit(layout, &srgb, to, options);
        let mut converted = vec![0; from.len() / layout.channels() * to.channels()];
        transform.ok()?.transform(from, &mut converted).ok()?;
        Some(converted)
    };
    let moved = |from: &[u8], to: &[u8]| from.iter().zip(to).any(|(a, b)| a.abs_diff(*b) > SAME);
    let data = if grey {
        let greys: Vec<u8> = (0..=u8::MAX).collect();
        let shown = convert(&greys, Layout::Gray, Layout::Rgb)?;
        let shown: Vec<u8> = shown.into_iter().step_by(3).collect();
        let mut data = raster.data.to_vec();
        for pixel in data.chunks_exact_mut(raster.channels()) {
            let grey = shown[usize::from(pixel[0])];
            pixel[..3].fill(grey);
        }
        moved(&greys, &shown).then_some(data)?
    } else {
        let steps = (0..216u8).flat_map(|at| [at / 36, at / 6 % 6, at % 6]);
        let samples: Vec<u8> = steps.map(|step| step * 51).collect();
        if !moved(&samples, &convert(&samples, Layout::Rgb, Layout::Rgb)?) {
            return None;
        }
        let layout = if raster.alpha {
            Layout::Rgba
        } else {
            Layout::Rgb
        };
        convert(&raster.data, layout, layout)?
    };
    Some(Raster {
        data: Cow::Owned(data),
        ..*raster
    })
}

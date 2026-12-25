fn scaled(value: u8, alpha: u8) -> u8 {
    ((u16::from(value) * u16::from(alpha) + 127) / 255) as u8
}

fn restored(value: u8, alpha: u8) -> u8 {
    ((u16::from(value) * 255 + u16::from(alpha) / 2) / u16::from(alpha)).min(255) as u8
}

pub fn premultiply(source: &[u8], target: &mut [u8]) -> bool {
    if source.len() != target.len() {
        return false;
    }
    let pairs = source.as_chunks::<4>().0.iter();
    for (&[r, g, b, a], to) in pairs.zip(target.as_chunks_mut::<4>().0) {
        *to = match a {
            255 => [r, g, b, a],
            _ => [scaled(r, a), scaled(g, a), scaled(b, a), a],
        };
    }
    true
}

pub fn straighten(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = *pixel;
        if a != 0 && a != 255 {
            *pixel = [restored(r, a), restored(g, a), restored(b, a), a];
        }
    }
}

pub fn argb(rgba: &[u8]) -> Vec<i32> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| i32::from_be_bytes([a, r, g, b]))
        .collect()
}

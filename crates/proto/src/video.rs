pub fn fit((width, height): (u32, u32), (max_width, max_height): (u32, u32)) -> (u32, u32) {
    let (width, height) = (width.max(1), height.max(1));
    if width <= max_width && height <= max_height {
        return (width, height);
    }
    let (w, h, max_w, max_h) = (
        u64::from(width),
        u64::from(height),
        u64::from(max_width),
        u64::from(max_height),
    );
    let (fit_w, fit_h) = if w * max_h <= h * max_w {
        (w * max_h / h, max_h)
    } else {
        (max_w, h * max_w / w)
    };
    let even = |side: u64| -> u32 { (u32::try_from(side).unwrap_or(u32::MAX) & !1).max(2) };
    (even(fit_w), even(fit_h))
}

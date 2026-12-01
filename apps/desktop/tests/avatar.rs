#[cfg(target_os = "linux")]
#[test]
fn preparing_a_large_photo_keeps_about_one_decoded_image_in_memory() {
    use std::io::Cursor;

    use coroom_desktop::avatar::prepare;

    let (width, height) = (6000u32, 4000u32);
    let decoded = u64::from(width) * u64::from(height) * 3;
    let jpeg = {
        let photo = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x ^ y) % 239) as u8])
        });
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(photo)
            .write_to(&mut out, image::ImageFormat::Jpeg)
            .expect("JPEG");
        out.into_inner()
    };
    if let Err(err) = std::fs::write("/proc/self/clear_refs", "5") {
        eprintln!("no /proc/self/clear_refs ({err}): the memory peak is not measured");
        return;
    }
    let before = status_kib("VmRSS:");
    assert!(
        status_kib("VmHWM:") <= before + 1024,
        "the peak was not reset"
    );
    let png = prepare(&jpeg).expect("prepared");
    let peak = (status_kib("VmHWM:") - before) * 1024;
    assert!(!png.is_empty());
    assert!(
        peak < decoded * 3 / 2,
        "peak of {} MB preparing a photo of {} MB decoded",
        peak >> 20,
        decoded >> 20
    );
}

#[cfg(target_os = "linux")]
fn status_kib(field: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
    status
        .lines()
        .find_map(|line| line.strip_prefix(field))
        .and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or_else(|| panic!("{field} in /proc/self/status"))
}

use winit::window::Icon;

const PNG: &[u8] = include_bytes!("../../../packaging/icons/coroom-256.png");

pub fn window_icon() -> Option<Icon> {
    let image = image::load_from_memory_with_format(PNG, image::ImageFormat::Png).ok()?;
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), width, height).ok()
}

use super::planes::p010_to_nv12;
use super::video_rect;

#[test]
fn p010_drops_to_the_high_byte_without_16_bit_textures() {
    let y = (573u16 << 6).to_le_bytes().repeat(4);
    let uv = [(512u16 << 6).to_le_bytes(), (512u16 << 6).to_le_bytes()].concat();
    let (y8, uv8) = p010_to_nv12(&y, 4, &uv, 4, (2, 2));
    assert_eq!(y8, vec![(573 >> 2) as u8; 4]);
    assert_eq!(uv8, vec![128, 128]);
}

#[test]
fn letterboxing_keeps_the_aspect_ratio() {
    assert_eq!(
        video_rect((1920, 1080), (1920, 1080)),
        [0.0, 0.0, 1920.0, 1080.0]
    );
    assert_eq!(
        video_rect((1920, 1080), (1920, 1440)),
        [0.0, 180.0, 1920.0, 1080.0]
    );
    assert_eq!(
        video_rect((1280, 720), (1600, 720)),
        [160.0, 0.0, 1280.0, 720.0]
    );
}

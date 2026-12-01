use super::AvatarImage;

#[test]
fn the_smallest_level_that_covers_twice_the_side_is_drawn() {
    let level = |side: u32| (side, vec![0u8; (side * side * 4) as usize]);
    let picture = AvatarImage::from_rgba_levels(vec![level(256), level(128), level(64), level(32)])
        .expect("avatar");
    let side_of = |side: f32| {
        let handle = picture.for_side(side);
        picture.levels().find(|(_, h)| h == handle).map(|(s, _)| *s)
    };
    assert_eq!(side_of(12.0), Some(32));
    assert_eq!(side_of(22.0), Some(64));
    assert_eq!(side_of(32.0), Some(64));
    assert_eq!(side_of(36.0), Some(128));
    assert_eq!(side_of(96.0), Some(256));
    assert_eq!(
        side_of(200.0),
        Some(256),
        "if none is large enough, the largest"
    );
    assert_eq!(picture.side(), 256);
}

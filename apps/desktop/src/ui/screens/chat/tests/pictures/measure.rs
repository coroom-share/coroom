use super::*;

#[test]
fn a_tile_uses_the_reduced_copy_unless_the_screen_needs_more() {
    let thumb = Still::thumb(464, 184, vec![0; 464 * 184 * 4]);
    let reduced = |density: f32| thumb.for_tile(64.0, density).id() != thumb.handle.id();
    assert!(reduced(1.0) && reduced(2.0));
    assert!(!reduced(3.0));
    let small = Still::thumb(60, 40, vec![0; 60 * 40 * 4]);
    assert_eq!(small.for_tile(64.0, 1.0).id(), small.handle.id());
}

#[test]
fn thumbnails_keep_the_aspect_within_the_bubble() {
    let size = |width, height| {
        let shown = thumb_size(width, height);
        (shown.width, shown.height)
    };
    assert_eq!(size(1200, 800), (232.0, 155.0));
    assert_eq!(size(900, 1200), (150.0, 200.0));
    assert_eq!(size(500, 500), (232.0, 232.0));
    assert_eq!(size(120, 90), (120.0, 90.0), "small ones are not blown up");
    assert_eq!(size(16, 16), (64.0, 64.0), "but the ring fits");
    assert_eq!(size(20, 30), (64.0, 64.0));
    assert_eq!(size(4000, 100), (232.0, 64.0));
    assert_eq!(size(100, 4000), (100.0, 300.0));
    assert_eq!(size(0, 0), (64.0, 64.0));
}

#[test]
fn a_picture_thinner_than_its_box_is_shown_whole_and_never_enlarged() {
    let whole = |width, height| {
        let whole = whole_in(width, height, thumb_size(width, height))?;
        Some((whole.width, whole.height))
    };
    assert_eq!(whole(16, 16), Some((16.0, 16.0)));
    assert_eq!(whole(600, 24), Some((232.0, 9.0)));
    assert_eq!(whole(40, 400), Some((30.0, 300.0)));
    assert_eq!(whole(5760, 1080), Some((232.0, 44.0)));
    assert_eq!(whole(1, 8000), Some((1.0, 300.0)));
    assert_eq!(whole(1920, 1080), None);
    assert_eq!(whole(1080, 6400), None, "a long capture fills it");
}

#[test]
fn thumbnails_are_decoded_for_a_dense_screen_and_never_enlarged() {
    assert_eq!(thumb_side(1200, 800), 465);
    assert_eq!(thumb_side(900, 1200), 400);
    assert_eq!(thumb_side(200, 100), 200);
    assert_eq!(thumb_side(600, 24), 464);
    let (width, height) = (1080, 6400);
    let side = thumb_side(width, height) as usize;
    let bytes = side * side * usize::from(width) / usize::from(height) * 4;
    assert!(bytes < UPLOAD_AT_ONCE, "it goes up with the frame");
}

#[test]
fn a_thumbnail_is_drawn_from_two_pixels_for_each_of_its_box() {
    let part = |width, height, shown| {
        let part = exact_part(width, height, shown)?;
        Some((part.x, part.y, part.width, part.height))
    };
    let wide = thumb_size(1280, 720);
    assert_eq!((wide.width, wide.height), (232.0, 131.0));
    assert_eq!(part(466, 262, wide), Some((1, 0, 464, 262)));
    let phone = thumb_size(1080, 2400);
    assert_eq!(part(300, 667, phone), Some((0, 33, 300, 600)));
    assert_eq!(part(120, 90, thumb_size(120, 90)), None, "its own size");
}

#[test]
fn the_viewer_fits_the_image_under_its_bar() {
    let stage = viewer_stage(Size::new(1180.0, 780.0));
    assert_eq!((stage.width, stage.height), (1068.0, 688.0));
    let shown = fitted(1200, 800, stage);
    assert_eq!((shown.width, shown.height), (1032.0, 688.0));
    let small = fitted(100, 50, stage);
    assert_eq!((small.width, small.height), (200.0, 100.0), "twice at most");
    assert_eq!(viewer_side(1200, 800, stage, 1.0), 1032);
    assert_eq!(viewer_side(1200, 800, stage, 2.0), 1200, "its own size");
    let tiny = viewer_stage(Size::new(10.0, 10.0));
    assert!(tiny.width >= 1.0 && tiny.height >= 1.0);
    let strip = fitted(1, 1500, stage);
    assert_eq!((strip.width, strip.height), (1.0, 688.0));
    assert_eq!(viewer_side(1, 1500, stage, 1.0), 688);
}

#[test]
fn a_copy_made_for_the_viewer_is_drawn_at_its_own_size() {
    let shown = Size::new(1068.0, 601.0);
    let own = |width, height, density| {
        let (part, size) = own_size(width, height, shown, density)?;
        Some((part.width, part.height, size.width, size.height))
    };
    assert_eq!(own(1068, 600, 1.0), Some((1068, 600, 1068.0, 600.0)));
    assert_eq!(own(1068, 601, 1.0), Some((1068, 600, 1068.0, 600.0)));
    assert_eq!(own(2136, 1201, 2.0), Some((2136, 1200, 1068.0, 600.0)));
    assert_eq!(own(464, 262, 1.0), None, "the thumbnail meanwhile");
    assert_eq!(own_size(1, 688, Size::new(1.0, 688.0), 1.0), None);
}

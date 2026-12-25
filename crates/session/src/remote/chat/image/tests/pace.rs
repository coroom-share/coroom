use std::time::Duration;

use coroom_transport::bulk::{BULK_CEILING_KBPS, BULK_FLOOR_KBPS};

use super::super::{
    CHAT_IMAGE_RELAY_FLOOR_KBPS, image_ceiling_kbps, image_upload_ceiling_kbps, room_video,
};

#[test]
fn a_guest_without_video_of_its_own_yields_to_that_of_the_others() {
    let ms = Duration::from_millis;
    assert_eq!(room_video(&[]), (0, Duration::ZERO), "nobody is watching");
    let watching = [
        (false, 9_000, ms(2)),
        (true, 12_000, ms(1)),
        (false, 6_000, ms(7)),
    ];
    assert_eq!(room_video(&watching), (12_000, ms(1)), "its own tells");
    let others = [watching[0], watching[2]];
    assert_eq!(room_video(&others), (6_000, ms(7)));
}

#[test]
fn images_take_a_quarter_of_what_video_uses() {
    assert_eq!(image_ceiling_kbps(0, None), BULK_CEILING_KBPS);
    assert_eq!(image_ceiling_kbps(8_000, None), 2_000);
    assert_eq!(image_ceiling_kbps(1_000, None), 250);
    assert_eq!(image_ceiling_kbps(300, None), BULK_FLOOR_KBPS);
    assert_eq!(image_ceiling_kbps(200_000, None), BULK_CEILING_KBPS);
}

#[test]
fn through_the_relay_images_fit_in_what_video_leaves_free() {
    assert_eq!(image_ceiling_kbps(8_000, Some(0)), 2_000, "no limit");
    assert_eq!(
        image_ceiling_kbps(7_692, Some(10_000)),
        CHAT_IMAGE_RELAY_FLOOR_KBPS,
        "video at the limit leaves the least"
    );
    assert_eq!(image_ceiling_kbps(4_000, Some(10_000)), 1_000);
    assert_eq!(image_ceiling_kbps(5_000, Some(10_000)), 1_250);
    assert_eq!(image_ceiling_kbps(5_600, Some(10_000)), 720);
    assert_eq!(image_ceiling_kbps(0, Some(10_000)), 8_000);
    assert_eq!(image_ceiling_kbps(0, Some(100_000)), BULK_CEILING_KBPS);
}

#[test]
fn uploads_follow_video_too_and_use_half_the_relay_limit() {
    assert_eq!(image_upload_ceiling_kbps(0, None), BULK_CEILING_KBPS);
    assert_eq!(image_upload_ceiling_kbps(8_000, None), 2_000);
    assert_eq!(image_upload_ceiling_kbps(300, None), BULK_FLOOR_KBPS);
    assert_eq!(image_upload_ceiling_kbps(0, Some(0)), BULK_CEILING_KBPS);
    assert_eq!(image_upload_ceiling_kbps(0, Some(10_000)), 5_000);
    assert_eq!(image_upload_ceiling_kbps(8_000, Some(10_000)), 2_000);
    assert_eq!(image_upload_ceiling_kbps(40_000, Some(10_000)), 5_000);
    assert_eq!(
        image_upload_ceiling_kbps(0, Some(300)),
        CHAT_IMAGE_RELAY_FLOOR_KBPS
    );
    assert_eq!(
        image_upload_ceiling_kbps(0, Some(1_000_000)),
        BULK_CEILING_KBPS
    );
}

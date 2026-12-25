use coroom_transport::bulk::{BULK_CEILING_KBPS, BULK_FLOOR_KBPS};

use super::super::{CHAT_IMAGE_RELAY_FLOOR_KBPS, image_ceiling_kbps, image_upload_ceiling_kbps};

#[test]
fn images_take_a_quarter_of_what_video_uses() {
    assert_eq!(image_ceiling_kbps(0, None), BULK_CEILING_KBPS);
    assert_eq!(image_ceiling_kbps(8_000, None), 2_000);
    assert_eq!(image_ceiling_kbps(1_000, None), BULK_FLOOR_KBPS);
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
fn uploads_through_the_relay_use_half_its_limit() {
    assert_eq!(image_upload_ceiling_kbps(None), BULK_CEILING_KBPS);
    assert_eq!(image_upload_ceiling_kbps(Some(0)), BULK_CEILING_KBPS);
    assert_eq!(image_upload_ceiling_kbps(Some(10_000)), 5_000);
    assert_eq!(
        image_upload_ceiling_kbps(Some(300)),
        CHAT_IMAGE_RELAY_FLOOR_KBPS
    );
    assert_eq!(
        image_upload_ceiling_kbps(Some(1_000_000)),
        BULK_CEILING_KBPS
    );
}

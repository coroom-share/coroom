use coroom_transport::bulk::{BULK_CEILING_KBPS, BULK_FLOOR_KBPS};
use coroom_transport::media::MAX_REPAIR_RATIO;

pub const CHAT_IMAGE_RELAY_FLOOR_KBPS: u32 = 256;

pub fn image_ceiling_kbps(video_kbps: u32, relay_cap_kbps: Option<u32>) -> u32 {
    let ceiling = match video_kbps {
        0 => BULK_CEILING_KBPS,
        video => (video / 4).clamp(BULK_FLOOR_KBPS, BULK_CEILING_KBPS),
    };
    match relay_cap_kbps.filter(|cap| *cap > 0) {
        Some(cap) => {
            let video = (f64::from(video_kbps) * (1.0 + MAX_REPAIR_RATIO)).ceil() as u32;
            let free = (cap - cap / 5).saturating_sub(video);
            ceiling.min(free.max(CHAT_IMAGE_RELAY_FLOOR_KBPS))
        }
        None => ceiling,
    }
}

pub fn image_upload_ceiling_kbps(relay_cap_kbps: Option<u32>) -> u32 {
    match relay_cap_kbps.filter(|cap| *cap > 0) {
        Some(cap) => (cap / 2).clamp(CHAT_IMAGE_RELAY_FLOOR_KBPS, BULK_CEILING_KBPS),
        None => BULK_CEILING_KBPS,
    }
}

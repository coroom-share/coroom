use std::time::Duration;

use coroom_transport::bulk::{BULK_CEILING_KBPS, BULK_FLOOR_KBPS};
use coroom_transport::media::MAX_REPAIR_RATIO;

pub const CHAT_IMAGE_RELAY_FLOOR_KBPS: u32 = 256;

pub const CHAT_IMAGE_YIELD_QUEUE: Duration = Duration::from_millis(5);

fn beside_video(video_kbps: u32) -> u32 {
    match video_kbps {
        0 => BULK_CEILING_KBPS,
        video => (video / 4).clamp(BULK_FLOOR_KBPS, BULK_CEILING_KBPS),
    }
}

pub(crate) fn room_video(watching: &[(bool, u32, Duration)]) -> (u32, Duration) {
    if let Some((_, video, queue)) = watching.iter().find(|(own, ..)| *own) {
        return (*video, *queue);
    }
    let video = watching.iter().map(|(_, video, _)| *video).min();
    let queue = watching.iter().map(|(_, _, queue)| *queue).max();
    (video.unwrap_or(0), queue.unwrap_or(Duration::ZERO))
}

pub fn image_ceiling_kbps(video_kbps: u32, relay_cap_kbps: Option<u32>) -> u32 {
    let ceiling = beside_video(video_kbps);
    match relay_cap_kbps.filter(|cap| *cap > 0) {
        Some(cap) => {
            let video = (f64::from(video_kbps) * (1.0 + MAX_REPAIR_RATIO)).ceil() as u32;
            let free = (cap - cap / 5).saturating_sub(video);
            ceiling.min(free.max(CHAT_IMAGE_RELAY_FLOOR_KBPS))
        }
        None => ceiling,
    }
}

pub fn image_upload_ceiling_kbps(video_kbps: u32, relay_cap_kbps: Option<u32>) -> u32 {
    let ceiling = beside_video(video_kbps);
    match relay_cap_kbps.filter(|cap| *cap > 0) {
        Some(cap) => ceiling.min((cap / 2).clamp(CHAT_IMAGE_RELAY_FLOOR_KBPS, BULK_CEILING_KBPS)),
        None => ceiling,
    }
}

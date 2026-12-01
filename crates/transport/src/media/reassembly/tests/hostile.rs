use std::time::{Duration, Instant};

use coroom_proto::media::{ObjectHeader, Track};

use super::{INTERVAL, packetize, payload};
use crate::media::datagram;
use crate::media::limits::{MAX_OPEN_GROUPS, MAX_PENDING_OBJECTS};
use crate::media::reassembly::ReceiverCore;

#[test]
fn hostile_groups_cannot_reserve_unbounded_memory() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    for track in Track::ALL {
        for group in 0..1024u32 {
            let header = ObjectHeader {
                track,
                flags: 0,
                group: group * 9,
                object: 0,
                object_count: u16::MAX,
                payload_len: 1,
                epoch_hint: 0,
            };
            core.push(&datagram(header, &[0]), now, None);
            let repair = ObjectHeader {
                flags: ObjectHeader::REPAIR,
                object: (group % 512) as u16,
                ..header
            };
            core.push(&datagram(repair, &[0]), now, None);
        }
    }
    assert!(core.pending_objects() <= MAX_PENDING_OBJECTS);
    assert!(core.open_group_count() <= MAX_OPEN_GROUPS * Track::ALL.len());
    assert!(core.stats().invalid > 0);

    let mut core = ReceiverCore::new(INTERVAL);
    for object in 0..40u16 {
        let repair = ObjectHeader {
            track: Track::Video,
            flags: ObjectHeader::REPAIR,
            group: 0,
            object,
            object_count: 5,
            payload_len: 0,
            epoch_hint: 0,
        };
        core.push(&datagram(repair, &[]), now, None);
    }
    let state = core.groups.get(&(Track::Video, 0)).expect("group");
    assert_eq!(state.repairs.len(), 5);

    core.poll(now + Duration::from_secs(1), Duration::from_millis(10));
    for source in &packetize(1, &payload(3000, 4), 1184, 0) {
        core.push(source, now + Duration::from_secs(1), None);
    }
    assert!(core.pop_frame().is_some());
}

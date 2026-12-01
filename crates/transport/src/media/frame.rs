use std::time::Instant;

use coroom_proto::media::Track;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteFrame {
    pub track: Track,
    pub group: u32,
    pub keyframe: bool,
    pub payload: Vec<u8>,
    pub first_arrival: Instant,
    pub received_at: Instant,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReceiverStats {
    pub delivered: u64,
    pub dropped: u64,
    pub recovered_fec: u64,
    pub recovered_nack: u64,
    pub nacks: u64,
    pub keyframe_requests: u64,
    pub received_bytes: u64,
    pub received_objects: u64,
    pub lost_objects: u64,
    pub invalid: u64,
    pub late: u64,
    pub surplus: u64,
}

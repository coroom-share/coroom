pub const INITIAL_REPAIR_RATIO: f64 = 0.10;

pub const MAX_REPAIR_RATIO: f64 = 0.30;

const FULL_REPAIR_LOSS: f64 = 0.05;

pub const FEC_FLOOR_RTT_INTERVALS: f64 = 2.0;

pub const FEC_FLOOR_MIN_OBJECTS: usize = 4;

pub fn repair_ratio_for_loss(loss: f64) -> f64 {
    MAX_REPAIR_RATIO * (loss / FULL_REPAIR_LOSS).clamp(0.0, 1.0)
}

pub(super) fn floor_repairs(count: usize, repairs: usize, floor: bool) -> usize {
    if floor && count >= FEC_FLOOR_MIN_OBJECTS {
        repairs.max(1).min(count)
    } else {
        repairs
    }
}

#[cfg(test)]
mod tests;

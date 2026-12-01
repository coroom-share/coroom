use super::*;

pub const ESTIMATE_DWELL: Duration = Duration::from_millis(1500);

pub const NOTICE: Duration = Duration::from_secs(3);

pub(super) const SPIN: Duration = Duration::from_millis(900);

pub(super) const SOUND_MENU: f32 = 300.0;

pub const PILL_FLASH: Duration = Duration::from_millis(2500);

pub(super) const DECODE_WINDOW: Duration = Duration::from_secs(5);

pub(super) const DECODE_ERRORS_NOTICE: u64 = 10;

pub(super) const CORRUPT_NOTICE_PERIOD: Duration = Duration::from_secs(60);

pub(super) const SOUND_MENU_HEIGHT: f32 = 120.0;

pub(super) const NOTICE_HEIGHT: f32 = 52.0;

pub const PAD_ANSWER_WAIT: Duration = Duration::from_secs(5);

pub(super) const PICKER_WIDTH: f32 = 320.0;

pub(super) const STEP_MIN: f32 = 44.0;

pub(super) const ESTIMATE_DIGITS: usize = 3;

pub(super) const WAITING_WIDTH: f32 = size::NARROW + 80.0;

pub(super) const LEVELS: [QualityLevel; 4] = [
    QualityLevel::Excellent,
    QualityLevel::Good,
    QualityLevel::Acceptable,
    QualityLevel::Poor,
];

pub(super) const PILL_HEIGHT: f32 = 36.0;

pub(super) const GROUP_PADDING: f32 = 2.0;

pub(super) const GROUP_SPACING: f32 = 2.0;

pub(super) const SINGLE_GROUP: f32 = size::CONTROL + 2.0 * GROUP_PADDING;

pub(super) const SPEAKER_SLIDE: f32 = 240.0;

pub(super) const PERSON_HEIGHT: f32 = 84.0;

pub(super) const PERSON_NAME_MAX: usize = 26;

pub(super) const BELOW_BAR: f32 = space::S + size::VIDEO_BAR + space::S;

pub(super) const STAGE_WIDTH: f32 = 480.0;

pub(super) const TALKING_LINE: f32 = 16.0;

pub(super) const PAUSED_OPACITY: f32 = 0.35;

pub(super) const MEMBER_AVATAR: f32 = 28.0;

pub(super) const SAFETY_GROUPS_PER_LINE: usize = 4;

pub(super) const RAIL_SEAT: f32 = 22.0;

pub(super) const RAIL_MARK: f32 = RAIL_SEAT + 4.0;

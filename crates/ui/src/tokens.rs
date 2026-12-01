use std::time::Duration;

pub mod space {
    pub const XXS: f32 = 4.0;
    pub const XS: f32 = 8.0;
    pub const S: f32 = 12.0;
    pub const M: f32 = 16.0;
    pub const L: f32 = 24.0;
    pub const XL: f32 = 32.0;

    pub const SCALE: [f32; 6] = [XXS, XS, S, M, L, XL];
}

pub mod radius {
    pub const CONTROL: f32 = 8.0;
    pub const CARD: f32 = 12.0;
    pub const DIALOG: f32 = 16.0;
    pub const PILL: f32 = 999.0;
    pub const CELL: f32 = 6.0;
}

pub mod text {
    pub const TITLE: f32 = 26.0;
    pub const HEADING: f32 = 18.0;
    pub const BODY: f32 = 14.0;
    pub const SECONDARY: f32 = 13.0;
    pub const CAPTION: f32 = 12.0;
    pub const CODE: f32 = 40.0;
    pub const DISPLAY: f32 = 48.0;
}

pub mod size {
    pub const SIDEBAR: f32 = 232.0;
    pub const CONTENT: f32 = 880.0;
    pub const NARROW: f32 = 440.0;
    pub const CONTROL: f32 = 36.0;
    pub const ICON: f32 = 16.0;
    pub const ICON_LARGE: f32 = 32.0;
    pub const AVATAR: f32 = 36.0;
    pub const DOT: f32 = 8.0;
    pub const STATS_PANEL: f32 = 340.0;
    pub const VIDEO_BAR: f32 = 52.0;
}

pub mod seat {
    pub const BACK: f32 = 0.42;
    pub const BASE: f32 = 0.18;
    pub const INITIALS: f32 = 0.4;
    pub const NUMBER: f32 = 0.36;
    pub const OUTLINE: f32 = 1.5;
    pub const LAMP: f32 = 0.28;
    pub const LAMP_MIN: f32 = 8.0;
    pub const LAMP_GAP: f32 = 2.0;
    pub const ROW: f32 = 44.0;
    pub const ROW_SMALL: f32 = 32.0;
    pub const ROW_MIN: usize = 4;
    pub const LABEL: f32 = 68.0;

    pub fn radii(side: f32) -> (f32, f32) {
        (side * BACK, side * BASE)
    }

    pub fn lamp(side: f32) -> f32 {
        (side * LAMP).round().max(LAMP_MIN)
    }
}

pub mod sign {
    pub const GROUP: usize = 3;

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Cell {
        pub width: f32,
        pub height: f32,
        pub text: f32,
        pub gap: f32,
        pub group_gap: f32,
        pub radius: f32,
    }

    pub const LARGE: Cell = Cell {
        width: 40.0,
        height: 52.0,
        text: 30.0,
        gap: 4.0,
        group_gap: 16.0,
        radius: super::radius::CONTROL,
    };

    pub const SMALL: Cell = Cell {
        width: 20.0,
        height: 26.0,
        text: 15.0,
        gap: 2.0,
        group_gap: 8.0,
        radius: super::radius::CELL,
    };
}

pub mod ticket {
    pub const DOT: f32 = 2.0;
    pub const PITCH: f32 = 6.0;
}

pub mod beak {
    pub const HEIGHT: f32 = 8.0;
    pub const HALF_WIDTH: f32 = 8.0;
}

pub mod motion {
    use super::Duration;

    pub const HOVER: Duration = Duration::from_millis(90);
    pub const PRESS: Duration = Duration::from_millis(60);
    pub const QUICK: Duration = Duration::from_millis(140);
    pub const PANEL: Duration = Duration::from_millis(200);
    pub const SCREEN: Duration = Duration::from_millis(260);
    pub const MOMENT: Duration = Duration::from_millis(420);
    pub const EXIT_PERCENT: u32 = 70;
    pub const STAGGER: Duration = Duration::from_millis(30);
    pub const STAGGER_MENU: Duration = Duration::from_millis(15);
    pub const SLIDE: f32 = 36.0;
    pub const PRESS_SCALE: f32 = 0.96;
    pub const TOAST: Duration = Duration::from_secs(4);
    pub const BAR_HIDE: Duration = Duration::from_millis(2500);
}

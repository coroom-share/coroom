use coroom_session::remote::VideoChange;

pub type Step = (
    &'static str,
    Option<(u32, u32)>,
    Option<u32>,
    Option<(u32, u32)>,
);

pub const STEPS: [Step; 12] = [
    (
        "cap 1920×1080",
        Some((1920, 1080)),
        None,
        Some((1920, 1080)),
    ),
    ("cap 1280×720", Some((1280, 720)), None, Some((1280, 720))),
    ("cap 640×360", Some((640, 360)), None, Some((640, 360))),
    ("odd cap 1001×701", Some((1001, 701)), None, None),
    (
        "cap 1000×1000 (other aspect ratio)",
        Some((1000, 1000)),
        None,
        None,
    ),
    (
        "cap 3840×2160 (larger than the source)",
        Some((3840, 2160)),
        None,
        None,
    ),
    ("30 fps", None, Some(30), None),
    ("144 fps", None, Some(144), None),
    ("240 fps", None, Some(240), None),
    ("15 fps", None, Some(15), None),
    (
        "1280×720 and 120 fps at once",
        Some((1280, 720)),
        Some(120),
        Some((1280, 720)),
    ),
    (
        "back to 2560×1440@60",
        Some((2560, 1440)),
        Some(60),
        Some((2560, 1440)),
    ),
];

pub fn invalid() -> [(&'static str, VideoChange); 3] {
    [
        (
            "cap 0×0",
            VideoChange {
                max_size: Some((0, 0)),
                ..VideoChange::default()
            },
        ),
        (
            "cap 1×1",
            VideoChange {
                max_size: Some((1, 1)),
                ..VideoChange::default()
            },
        ),
        (
            "0 fps",
            VideoChange {
                fps: Some(0),
                ..VideoChange::default()
            },
        ),
    ]
}

pub fn burst(i: u32) -> VideoChange {
    if i.is_multiple_of(2) {
        let sizes = [(1920, 1080), (1280, 720), (2560, 1440), (854, 480)];
        VideoChange {
            max_size: Some(sizes[(i as usize / 2) % 4]),
            ..VideoChange::default()
        }
    } else {
        let rates = [30, 144, 60, 240, 90];
        VideoChange {
            fps: Some(rates[(i as usize / 2) % 5]),
            ..VideoChange::default()
        }
    }
}

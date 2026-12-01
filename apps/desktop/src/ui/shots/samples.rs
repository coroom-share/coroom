use super::*;

pub(crate) const SAMPLE_AVATARS: [(&str, [[u8; 3]; 2]); 3] = [
    ("Ana", [[0x3d, 0x7e, 0xd8], [0x1c, 0x3f, 0x8a]]),
    ("Bea", [[0xe0, 0x8a, 0x3c], [0xa8, 0x3a, 0x2a]]),
    ("Dani", [[0x3c, 0xb0, 0x8a], [0x1d, 0x5e, 0x66]]),
];

pub(crate) fn sample_avatar(name: &str) -> Option<u64> {
    SAMPLE_AVATARS
        .iter()
        .position(|(sample, _)| *sample == name)
        .map(|index| 0x5a_0000 + index as u64)
}

pub(crate) fn sample_avatar_image([top, bottom]: [[u8; 3]; 2]) -> coroom_ui::avatar::AvatarImage {
    let side = coroom_transport::proto::api::AVATAR_SIDE_MAX;
    let center = side as f32 / 2.0;
    let image = image::RgbaImage::from_fn(side, side, |x, y| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let t = y / side as f32;
        let mix = |a: u8, b: u8| f32::from(a) * (1.0 - t) + f32::from(b) * t;
        let background = [0, 1, 2].map(|i| mix(top[i], bottom[i]));
        let head = 50.0 - ((x - center).powi(2) + (y - 104.0).powi(2)).sqrt();
        let shoulders =
            (1.0 - (((x - center) / 96.0).powi(2) + ((y - 262.0) / 92.0).powi(2)).sqrt()) * 92.0;
        let cover = head.max(shoulders).clamp(0.0, 1.0);
        let pixel = background.map(|channel| channel + (240.0 - channel) * cover * 0.85);
        image::Rgba([pixel[0] as u8, pixel[1] as u8, pixel[2] as u8, 255])
    });
    coroom_ui::avatar::AvatarImage::from_rgba_levels(
        crate::avatar::levels(&image)
            .into_iter()
            .map(|level| (level.width(), level.into_raw()))
            .collect(),
    )
    .expect("sample avatar")
}

pub(crate) const SAMPLE_FINGERPRINT: &str =
    "9c4e1a7f3b2d8e60c5f19a4b7d2e0c83f6a15b9e4d7c2a08b3f61e5d9c7a4b20";

pub(crate) fn safety() -> SafetyNumber {
    SafetyNumber::between(&[7; 32], &[11; 32])
}

pub(crate) fn friend(id: u64, username: &str, display_name: &str, online: bool) -> Friend {
    Friend {
        id,
        username: username.to_owned(),
        display_name: display_name.to_owned(),
        online,
        activity: Default::default(),
        avatar: sample_avatar(display_name),
    }
}

pub(crate) fn signed_in(app: &mut App, page: Page) {
    app.update(Message::Event(Event::SignedIn(Ok(AccountInfo {
        server: server_entry(),
        username: "ana".to_owned(),
        display_name: "Ana".to_owned(),
        user_id: 1,
        device: "Ana's laptop".to_owned(),
        fingerprint: "a1".repeat(32),
        avatar: sample_avatar("Ana"),
    }))));
    app.update(Message::Event(Event::Friends(Ok(Friends {
        friends: vec![
            friend(2, "bea", "Bea", true),
            friend(3, "carla", "Carla", true),
            friend(4, "dani", "Dani", false),
            friend(5, "eli", "Eli", false),
        ],
        incoming: vec![FriendRequest {
            id: 6,
            user: friend(6, "fran", "Fran", true),
            created_at: 1_760_000_000,
        }],
        outgoing: vec![FriendRequest {
            id: 7,
            user: friend(7, "gael", "Gael", false),
            created_at: 1_760_100_000,
        }],
    }))));
    app.update(Message::Event(Event::Usage(Ok(Usage {
        month: "2026-10".to_owned(),
        bytes: 18_400_000_000,
        quota_bytes: Some(50_000_000_000),
        relay_enabled: true,
        days: Vec::new(),
    }))));
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(12.0),
        online: true,
    }));
    app.update(Message::Navigate(page));
    app.toasts.clear();
}

pub(crate) fn servers(app: &mut App) {
    app.screen = Screen::Login;
    app.login.step = Step::Servers;
}

pub(crate) fn probe_result() -> ServerProbe {
    ServerProbe {
        name: "Game room".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        protocol: coroom_transport::proto::PROTOCOL_VERSION,
        http3: true,
        udp_reachable: Some(true),
        fingerprint: SAMPLE_FINGERPRINT.to_owned(),
        untrusted: Some("self-signed certificate".to_owned()),
    }
}

pub(crate) fn new_server(app: &mut App) {
    app.screen = Screen::Login;
    app.login.step = Step::AddServer;
    app.login.url = "https://salon.example.net".to_owned();
    app.login.probe = Probe::Done {
        url: app.login.url.clone(),
        probe: probe_result(),
    };
}

pub(crate) fn sign_in(app: &mut App) {
    app.screen = Screen::Login;
    app.login.step = Step::SignIn;
    app.login.server = Some(server_entry());
    app.login.username = "ana".to_owned();
    app.login.password = "change-me".to_owned();
    app.login.device = "Ana's laptop".to_owned();
}

pub(crate) fn create_account(app: &mut App) {
    sign_in(app);
    app.login.invitation = true;
    app.login.code = "QX7P-2M4K".to_owned();
    app.login.display_name = "Ana".to_owned();
    app.login.password2 = "change".to_owned();
    app.login.errors.password2 = Some(t!("login-passwords-not-match").to_owned());
}

pub(crate) fn playing(apps: &[(&str, &str)]) -> Vec<coroom_session::audio::apps::PlayingApp> {
    apps.iter()
        .map(|(key, name)| coroom_session::audio::apps::PlayingApp::new(key, name, Vec::new()))
        .collect()
}

pub(crate) fn unix_ago(ago: Duration) -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(now.saturating_sub(ago).as_secs()).unwrap_or_default()
}

pub(crate) fn sample_doctor() -> Vec<String> {
    let mut lines = vec![
        format!("Coroom {}", env!("CARGO_PKG_VERSION")),
        "Operating system: Linux x86_64 (Wayland)".to_owned(),
        format!(
            "Protocol version: {}",
            coroom_transport::proto::PROTOCOL_VERSION
        ),
    ];
    lines.extend(
        [
            "Compiled capture backends: pipewire, synthetic",
            "Screen capture: ScreenCast portal available (PipeWire 1.4)",
            "Graphics adapter: dedicated GPU (Vulkan 1.4)",
            "Host input:",
            "  keyboard and mouse: libei through the RemoteDesktop portal",
            "  virtual gamepads: uinput available",
            "Audio:",
            "  PipeWire: application and system capture",
            "  devices: USB microphone (input), built-in speakers (output)",
            "Video codecs (a real probe of each combination):",
            "  H.265 Vulkan Video: encodes and decodes",
            "  AV1 Vulkan Video: decodes",
            "  H.264 openh264: encodes and decodes (fallback)",
            "Zero copy:",
            "  imports DMA-BUF (12 modifiers)",
            "  presentation: decoder Vulkan images without a copy",
        ]
        .into_iter()
        .map(str::to_owned),
    );
    lines
}

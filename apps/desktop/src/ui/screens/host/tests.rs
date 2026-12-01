use super::*;
use crate::ui::app::tests::app;
use coroom_transport::proto::api::{Friend, Friends};

fn status(id: u32, name: &str) -> GuestStatus {
    GuestStatus {
        guest: GuestId(id),
        user: u64::from(id) + 10,
        avatar: None,
        name: name.into(),
        public_key: [0; 32],
        fingerprint: "ab".repeat(32),
        safety_number: coroom_transport::crypto::SafetyNumber::between(&[1; 32], &[2; 32]),
        permissions: Permissions::VIEW_ONLY,
        leaf: id,
        path: None,
        remote: None,
        rtt_ms: None,
        target_kbps: None,
        link_kbps: None,
        candidates: Vec::new(),
        input_key: true,
        input: Default::default(),
        gamepad: None,
        gamepad_problem: None,
        can_host: true,
        device: None,
        video_paused: false,
    }
}

fn open_room(app: &mut App) {
    app.update(Message::Host(Msg::Start));
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "K7Q2MZ".into(),
        fingerprint: "cd".repeat(32),
    })));
    app.update(Message::Event(Event::HostGuests(
        vec![status(1, "Bea"), status(2, "Carla")],
        HostVoice::default(),
    )));
}

fn playing(keys: &[&str]) -> Vec<PlayingApp> {
    keys.iter()
        .map(|key| PlayingApp::new(key, key.trim_end_matches(".exe"), Vec::new()))
        .collect()
}

fn window(id: u64, title: &str, app: Option<&str>) -> CaptureTarget {
    CaptureTarget::Window {
        id,
        title: title.into(),
        app: app.map(str::to_owned),
    }
}

fn friend(id: u64, name: &str, online: bool) -> Friend {
    Friend {
        id,
        username: name.to_lowercase(),
        display_name: name.to_owned(),
        online,
        activity: Default::default(),
        avatar: None,
    }
}

mod alert;
mod codecs;
mod live;
mod people;
mod picker;
mod preview;
mod refresh;
mod requests;
mod video;

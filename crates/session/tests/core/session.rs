use std::sync::Arc;

use coroom_session::latency::LatencyLedger;
use coroom_session::loopback::{self, LoopbackConfig};
use coroom_session::{
    GuestId, LocalSession, Permissions, Role, Session, SessionError, SessionState, capture, codec,
};

struct GuestSession {
    state: SessionState,
}

impl GuestSession {
    fn transition(&mut self, to: SessionState) -> Result<(), SessionError> {
        if !self.state.can_transition_to(to) {
            return Err(SessionError::InvalidTransition {
                from: self.state,
                to,
            });
        }
        self.state = to;
        Ok(())
    }
}

impl Session for GuestSession {
    fn role(&self) -> Role {
        Role::Guest
    }

    fn state(&self) -> SessionState {
        self.state
    }

    fn start(&mut self) -> Result<(), SessionError> {
        self.transition(SessionState::Connecting)
    }

    fn set_paused(&mut self, _paused: bool) -> Result<(), SessionError> {
        Err(SessionError::HostOnly)
    }

    fn set_permissions(&mut self, _: GuestId, _: Permissions) -> Result<(), SessionError> {
        Err(SessionError::HostOnly)
    }

    fn kick(&mut self, _guest: GuestId) -> Result<(), SessionError> {
        Err(SessionError::HostOnly)
    }

    fn close(&mut self) {
        self.state = SessionState::Closed;
    }
}

fn assert_send<T: Send + ?Sized>() {}

#[test]
fn session_is_send_and_object_safe() {
    assert_send::<dyn Session>();
    let mut session: Box<dyn Session> = Box::new(GuestSession {
        state: SessionState::Idle,
    });
    assert_eq!(session.start(), Ok(()));
    assert_eq!(session.state(), SessionState::Connecting);
    assert_eq!(session.kick(GuestId(1)), Err(SessionError::HostOnly));
    session.close();
    assert_eq!(session.state(), SessionState::Closed);
}

#[test]
fn closed_sessions_cannot_restart() {
    assert!(!SessionState::Closed.can_transition_to(SessionState::Connecting));
    assert!(SessionState::Paused.can_transition_to(SessionState::Active));
    assert!(!SessionState::Idle.can_transition_to(SessionState::Active));
}

#[test]
fn guests_join_with_voice_unless_the_room_mutes_them() {
    assert_eq!(Permissions::VIEW_ONLY, Permissions::default());
    let entry = Permissions::on_entry(false);
    assert!(entry.voice && !entry.keyboard_mouse && entry.gamepad_slot.is_none());
    assert_eq!(Permissions::on_entry(true), Permissions::VIEW_ONLY);
}

fn local_session(config: LoopbackConfig) -> LocalSession {
    LocalSession::new(
        Box::new(capture::synthetic::SyntheticCapturer::new(160, 90, 60)),
        Box::new(codec::openh264::OpenH264Encoder::new()),
        Box::new(codec::openh264::OpenH264Decoder::new().expect("decoder")),
        Box::new(loopback::NullSink),
        Arc::new(LatencyLedger::new()),
        config,
    )
}

#[test]
fn local_session_runs_the_pipeline_as_host() {
    assert_send::<LocalSession>();
    let mut session = local_session(LoopbackConfig {
        width: 160,
        height: 90,
        fps: 60,
        bitrate_kbps: 500,
        frames: Some(10),
        yuv444: false,
        hdr: false,
    });
    assert_eq!(session.role(), Role::Host);
    assert_eq!(session.state(), SessionState::Idle);
    session.start().unwrap();
    assert_eq!(session.state(), SessionState::Active);
    assert_eq!(
        session.kick(GuestId(3)),
        Err(SessionError::UnknownGuest(GuestId(3)))
    );
    assert_eq!(
        session.set_permissions(GuestId(4), Permissions::VIEW_ONLY),
        Err(SessionError::UnknownGuest(GuestId(4)))
    );
    session.set_paused(true).unwrap();
    assert_eq!(session.state(), SessionState::Paused);
    session.set_paused(false).unwrap();
    let pipeline = session.pipeline().expect("pipeline running");
    assert!(pipeline.wait(std::time::Duration::from_secs(20)));
    session.close();
    assert_eq!(session.state(), SessionState::Closed);
    assert!(session.summary().expect("summary").frames_presented >= 10);
    assert!(session.start().is_err(), "a closed session does not resume");
}

#[test]
fn local_session_reports_start_failures() {
    let mut session = local_session(LoopbackConfig {
        width: 0,
        ..LoopbackConfig::default()
    });
    assert!(matches!(session.start(), Err(SessionError::Media(_))));
    assert_eq!(session.state(), SessionState::Closed);
}

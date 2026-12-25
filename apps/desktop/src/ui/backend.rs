use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use coroom_render::wgpu::VideoImporter;
use coroom_session::capture::{RestoreTokenSink, ShareKind};
use coroom_session::codec::DecodeOutput;
use coroom_session::latency::{LatencyLedger, LatencySummary};
use coroom_session::lobby::{self, LobbyEvent};
use coroom_session::loopback::LoopbackPipeline;
use coroom_session::preview::PreviewTap;
use coroom_session::remote::{AudioControl, GuestInput, RemoteSession, SessionEvent};
use coroom_session::{Session as _, SessionError};
use coroom_transport::crypto::Identity;
use coroom_transport::proto::signal::SignalMessage;

use super::app::{
    AccountInfo, App, AudioDevice, Effect, Event, GuestEnd, HostRequest, HostVoice, Invitation,
    Message, MicTest, MicTestError, VideoSupport,
};
use super::compose::Compositor;
use super::screens::guest::Stats;
use super::screens::host::{ShareOptions, SourceChoice};
use super::settings::{CodecChoice, DecoderChoice, ServerEntry, Settings, VoiceMode};
use super::video::{FeedSink, VideoFeed, Wake};
use crate::account::{self, AccountOptions, AccountStorage, AccountStore};
use crate::probe::{ProbeOptions, Source, start_pipeline_with, to_present_frame};
use crate::remote::{
    AutoAllow, Ended, HostAudioOptions, HostOptions, JoinAudioOptions, JoinOptions, NetOptions,
    RoomError, host_encoders, load_identity, prepare_host, share_source, start_guest,
    start_prepared_host,
};

mod execute;

mod failures;
use failures::{failed, session_failed};

mod execute_guest;
mod execute_room;
mod execute_system;

mod host;

mod join;

mod session;

mod jobs;
use jobs::*;

mod live;
use live::*;

mod mic;
pub use mic::*;

mod pictures;

mod restore;
use restore::*;

pub type Notify = Arc<dyn Fn(Message) + Send + Sync>;

pub const GUEST_STATS_PERIOD: Duration = Duration::from_millis(250);

pub const HOST_STATUS_PERIOD: Duration = Duration::from_millis(500);

pub const HOST_START_TIMEOUT: Duration = Duration::from_secs(20);

const SHUTDOWN_WAIT: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub struct GuestControls {
    pub input: GuestInput,
    pub audio: AudioControl,
    pub push_to_talk: Option<String>,
}

struct GuestRun {
    session: Shared,
    controls: GuestControls,
}

struct LocalRun {
    pipeline: Option<LoopbackPipeline>,
    ledger: Arc<LatencyLedger>,
}

struct Lobby {
    stop: Arc<AtomicBool>,
    server: Option<String>,
    commands: mpsc::Sender<SignalMessage>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Backend {
    notify: Notify,
    wake: Wake,
    importer: Option<VideoImporter>,
    output: DecodeOutput,
    settings_path: PathBuf,
    host: Arc<Mutex<Option<Shared>>>,
    guest: Arc<Mutex<Option<GuestRun>>>,
    guest_result: Arc<Mutex<Option<Ended>>>,
    join_cancel: Option<Arc<AtomicBool>>,
    lobby: Option<Lobby>,
    local: Arc<Mutex<Option<LocalRun>>>,
    hdr_display: Option<bool>,
    compositor: Option<Arc<Compositor>>,
    settings_save: Option<thread::JoinHandle<()>>,
    mic_test: Option<Arc<RunningMicTest>>,
    updates: crate::update::Worker,
}

impl Backend {
    pub fn new(
        notify: Notify,
        wake: Wake,
        importer: Option<VideoImporter>,
        output: DecodeOutput,
        settings_path: PathBuf,
        compositor: Option<Arc<Compositor>>,
    ) -> Self {
        Self {
            notify,
            wake,
            importer,
            output,
            settings_path,
            host: Arc::new(Mutex::new(None)),
            guest: Arc::new(Mutex::new(None)),
            guest_result: Arc::new(Mutex::new(None)),
            join_cancel: None,
            lobby: None,
            local: Arc::new(Mutex::new(None)),
            hdr_display: None,
            compositor,
            settings_save: None,
            mic_test: None,
            updates: crate::update::Worker::default(),
        }
    }

    fn feed(&self, importer: Option<VideoImporter>) -> Arc<VideoFeed> {
        VideoFeed::new(importer, Arc::clone(&self.wake), self.compositor.as_ref())
    }

    pub fn set_hdr_display(&mut self, available: bool) {
        self.hdr_display = Some(available);
    }

    fn spawn(&self, name: &str, job: impl FnOnce(Notify) + Send + 'static) {
        self.spawn_or(name, Event::Failed, job);
    }

    fn spawn_or(
        &self,
        name: &str,
        on_panic: fn(String) -> Event,
        job: impl FnOnce(Notify) + Send + 'static,
    ) -> Option<thread::JoinHandle<()>> {
        spawn_job(Arc::clone(&self.notify), name, on_panic, job)
    }

    pub fn guest_controls(&self) -> Option<GuestControls> {
        lock(&self.guest).as_ref().map(|run| run.controls.clone())
    }

    fn room_audio(&self, host: bool) -> Option<AudioControl> {
        if host {
            lock(&self.host)
                .clone()
                .map(|session| lock(&session).audio())
        } else {
            self.guest_controls().map(|controls| controls.audio)
        }
    }

    pub fn update_room(&self, open: bool) {
        self.updates.set_room_open(open);
    }
}

#[cfg(test)]
mod tests;

mod options;
pub use options::*;

mod lifecycle;

mod support;
pub use support::*;

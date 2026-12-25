mod ops;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use coroom_audio::apps::AppFilter;
use coroom_capture::{CaptureOptions, GpuFrames};
use coroom_codec::{Codec, VideoFormat};
use coroom_transport::Path;
use coroom_transport::PeerConnection;
use coroom_transport::bulk::BulkPacer;
use coroom_transport::crypto::hpke::PairwiseSecret;
use coroom_transport::crypto::{Identity, MediaKeyRing, SafetyNumber};
use coroom_transport::media::MediaReceiver;
use coroom_transport::nat::PortMapping;
use coroom_transport::quic::ControlSender;
use crossbeam_channel as channel;
use tokio::sync::mpsc;

use super::{AudioControl, Command, GuestInput, GuestStatus, SessionEvent, audio, chat, input};
use crate::latency::LatencyLedger;
use crate::loopback::{DecodeControl, Shared};
use crate::{GuestId, Role, SessionError, SessionState};

#[derive(Default)]
pub(crate) struct GuestLink {
    pub(crate) path: Option<Path>,
    pub(crate) connection: Option<PeerConnection>,
    pub(crate) receiver: Option<Arc<MediaReceiver>>,
    pub(crate) control: Option<ControlSender>,
    pub(crate) bulk: Option<Arc<Mutex<BulkPacer>>>,
    pub(crate) relay_max_kbps: u32,
    pub(crate) target_kbps: u32,
    pub(crate) safety_number: Option<SafetyNumber>,
    pub(crate) host_fingerprint: String,
    pub(crate) host_name: String,
    pub(crate) host_user: u64,
    pub(crate) host_avatar: Option<u64>,
}

#[derive(Default)]
pub(super) struct End {
    pub(super) done: bool,
    pub(super) reason: Option<SessionError>,
}

pub(crate) struct Core {
    pub(crate) role: Role,
    pub(super) state: Mutex<SessionState>,
    pub(super) events: channel::Sender<SessionEvent>,
    pub(super) events_rx: channel::Receiver<SessionEvent>,
    pub(super) end: Mutex<End>,
    pub(crate) shared: Arc<Shared>,
    pub(crate) ledger: Arc<LatencyLedger>,
    pub(crate) ring: MediaKeyRing,
    pub(crate) sframe: bool,
    pub(crate) identity: Arc<Identity>,
    pub(crate) room_code: Mutex<Option<String>>,
    pub(crate) epoch: AtomicU64,
    pub(crate) host_leaf: AtomicU32,
    pub(crate) removed: AtomicBool,
    pub(crate) guests: Mutex<BTreeMap<GuestId, GuestStatus>>,
    pub(crate) link: Mutex<GuestLink>,
    pub(crate) port_mapping: Mutex<Option<PortMapping>>,
    pub(crate) input_keys: Mutex<BTreeMap<u32, PairwiseSecret>>,
    pub(crate) host_input: Mutex<Option<Arc<input::HostInput>>>,
    pub(crate) guest_input: GuestInput,
    pub(crate) decode: Mutex<Option<Arc<DecodeControl>>>,
    pub(crate) software_decoder: AtomicBool,
    pub(crate) clock_origin: Instant,
    pub(crate) audio: AudioControl,
    pub(crate) joined_once: AtomicBool,
    pub(crate) reconnect_attempts: AtomicU32,
    pub(crate) own_peer_id: AtomicU32,
    pub(crate) cursor_seq: AtomicU32,
    pub(crate) cursor_datagram_us: AtomicU64,
    pub(crate) audio_tx: Mutex<Option<channel::Sender<audio::Packet>>>,
    pub(crate) commands: Mutex<Option<mpsc::UnboundedSender<Command>>>,
    pub(crate) capture_setup: Mutex<Option<(GpuFrames, CaptureOptions)>>,
    pub(crate) game_filter: Mutex<Option<AppFilter>>,
    pub(crate) game_audio: AtomicBool,
    pub(crate) chat: Mutex<chat::ChatState>,
    pub(crate) images: chat::image::Images,
    pub(crate) video_paused: AtomicBool,
    pub(crate) video_resumed: Mutex<Option<Instant>>,
    pub(crate) host_sharing: AtomicBool,
    pub(crate) held_codec: Mutex<Option<(Codec, VideoFormat)>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Core {
    pub(super) fn new(
        role: Role,
        identity: Identity,
        ledger: Arc<LatencyLedger>,
        sframe: bool,
    ) -> Self {
        let (events, events_rx) = channel::unbounded();
        Self {
            role,
            state: Mutex::new(SessionState::Idle),
            events,
            events_rx,
            end: Mutex::new(End::default()),
            shared: Arc::new(Shared::default()),
            ledger,
            ring: MediaKeyRing::new(),
            sframe,
            identity: Arc::new(identity),
            room_code: Mutex::new(None),
            epoch: AtomicU64::new(0),
            host_leaf: AtomicU32::new(0),
            removed: AtomicBool::new(false),
            guests: Mutex::new(BTreeMap::new()),
            link: Mutex::new(GuestLink::default()),
            input_keys: Mutex::new(BTreeMap::new()),
            host_input: Mutex::new(None),
            guest_input: GuestInput::default(),
            decode: Mutex::new(None),
            software_decoder: AtomicBool::new(false),
            clock_origin: Instant::now(),
            audio: {
                let audio = AudioControl::default();
                if !cfg!(test) {
                    audio.fall_back_to_system_devices();
                }
                audio
            },
            audio_tx: Mutex::new(None),
            commands: Mutex::new(None),
            capture_setup: Mutex::new(None),
            game_filter: Mutex::new(None),
            game_audio: AtomicBool::new(false),
            chat: Mutex::new(chat::ChatState::default()),
            images: chat::image::Images::default(),
            joined_once: AtomicBool::new(false),
            reconnect_attempts: AtomicU32::new(0),
            own_peer_id: AtomicU32::new(0),
            cursor_seq: AtomicU32::new(0),
            cursor_datagram_us: AtomicU64::new(0),
            port_mapping: Mutex::new(None),
            video_paused: AtomicBool::new(false),
            video_resumed: Mutex::new(None),
            host_sharing: AtomicBool::new(true),
            held_codec: Mutex::new(None),
        }
    }
}

use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use coroom_input::inject::EisProvider;
use coroom_input::{InputEvent, InputSink};
use coroom_transport::PeerConnection;
use coroom_transport::crypto::hpke::PairwiseSecret;
use coroom_transport::crypto::input::{InputCipher, Role};
use coroom_transport::media::MediaSender;
use coroom_transport::proto::input::{InputState, PadData};
use crossbeam_channel::{Sender, unbounded};

use super::readers::{datagram_reader, stream_acceptor};
use super::worker::Worker;
use crate::remote::{Core, lock};
use crate::{GuestId, Permissions, SessionError};

pub(crate) enum Job {
    Packet {
        guest: GuestId,
        seq: u32,
        received: Instant,
        queued_us: u16,
        network_us: Option<u64>,
        events: Vec<InputEvent>,
        edge_seq: u16,
        state: InputState,
        pads: Vec<PadData>,
    },
    Declare {
        guest: GuestId,
        pads: Vec<PadData>,
    },
    Permissions {
        guest: GuestId,
        permissions: Permissions,
    },
    Paused(bool),
    VideoPaused {
        guest: GuestId,
        paused: bool,
    },
    Eis(EisProvider),
    GuestGone(GuestId),
}

struct KeyEntry {
    guest: GuestId,
    cipher: Arc<Mutex<InputCipher>>,
}

pub(crate) struct HostInput {
    jobs: Sender<Job>,
    keys: Mutex<HashMap<u32, KeyEntry>>,
    pub(super) rejected: AtomicU64,
}

impl HostInput {
    pub(crate) fn start(
        core: &Arc<Core>,
        sink: Box<dyn InputSink>,
    ) -> Result<(Arc<HostInput>, JoinHandle<()>), SessionError> {
        let (jobs, rx) = unbounded();
        let worker_core = Arc::clone(core);
        let thread = std::thread::Builder::new()
            .name("inject".into())
            .spawn(move || Worker::new(worker_core, sink).run(&rx))
            .map_err(|err| {
                SessionError::Media(format!("could not create the inject thread: {err}"))
            })?;
        Ok((
            Arc::new(HostInput {
                jobs,
                keys: Mutex::new(HashMap::new()),
                rejected: AtomicU64::new(0),
            }),
            thread,
        ))
    }

    pub(crate) fn job(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    pub(crate) fn add_guest(&self, guest: GuestId, secret: &PairwiseSecret) -> Result<(), String> {
        let cipher =
            InputCipher::from_pairwise(secret, Role::Host).map_err(|err| err.to_string())?;
        let mut keys = lock(&self.keys);
        keys.retain(|_, entry| entry.guest != guest);
        keys.insert(
            cipher.key_id(),
            KeyEntry {
                guest,
                cipher: Arc::new(Mutex::new(cipher)),
            },
        );
        Ok(())
    }

    pub(crate) fn remove_guest(&self, guest: GuestId) {
        lock(&self.keys).retain(|_, entry| entry.guest != guest);
        self.job(Job::GuestGone(guest));
    }

    pub(super) fn key(&self, key_id: u32) -> Option<(GuestId, Arc<Mutex<InputCipher>>)> {
        lock(&self.keys)
            .get(&key_id)
            .map(|entry| (entry.guest, Arc::clone(&entry.cipher)))
    }

    pub(crate) fn spawn_readers(
        self: &Arc<Self>,
        core: &Arc<Core>,
        conn: &PeerConnection,
        only: Option<GuestId>,
        clock: &Arc<MediaSender>,
    ) {
        tokio::spawn(datagram_reader(
            Arc::clone(self),
            conn.clone(),
            only,
            Arc::clone(clock),
        ));
        tokio::spawn(stream_acceptor(
            Arc::clone(self),
            Arc::clone(core),
            conn.clone(),
            only,
        ));
    }
}

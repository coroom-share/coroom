use super::*;

pub struct InputSender {
    tx: Option<Sender<(Instant, Item)>>,
    stats: Arc<SenderStats>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for InputSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputSender")
            .field("stats", &self.stats.snapshot())
            .finish_non_exhaustive()
    }
}

#[allow(unsafe_code)]
pub(super) fn fine_timers() {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::System::Threading::{
            GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
            ProcessPowerThrottling, SetProcessInformation,
        };

        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
                StateMask: 0,
            };
            let throttling = unsafe {
                SetProcessInformation(
                    GetCurrentProcess(),
                    ProcessPowerThrottling,
                    std::ptr::from_ref(&state).cast(),
                    std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                )
            };
            if let Err(err) = throttling {
                debug!(error = %err, "no exemption from timer throttling");
            }
            let result = unsafe { windows::Win32::Media::timeBeginPeriod(1) };
            if result != 0 {
                tracing::warn!(result, "could not ask for 1 ms timer resolution");
            }
        });
    }
}

impl InputSender {
    pub fn spawn(
        link: Arc<dyn InputLink>,
        cipher: Arc<Mutex<InputCipher>>,
    ) -> Result<InputSender, InputError> {
        fine_timers();
        let (tx, rx) = unbounded();
        let stats = Arc::new(SenderStats::default());
        let worker = Worker {
            link,
            cipher,
            stats: Arc::clone(&stats),
            plain: Box::new([0u8; MAX_PACKET_BYTES]),
            sealed: Vec::with_capacity(256),
            state: InputState::default(),
            changed_at: None,
            repeated: 0,
            carrying_change: false,
            last_sent: None,
            edges: VecDeque::new(),
            edge_first: 0,
            outgoing: Vec::with_capacity(MAX_EVENTS),
            reports: Vec::new(),
            report_at: None,
            report_repeated: 0,
        };
        let thread = thread::Builder::new()
            .name("input".into())
            .spawn(move || worker.run(&rx))
            .map_err(|err| InputError::Backend(format!("input thread: {err}")))?;
        Ok(InputSender {
            tx: Some(tx),
            stats,
            thread: Some(thread),
        })
    }

    pub fn send(&self, event: InputEvent) {
        self.send_at(event, Instant::now());
    }

    pub fn send_at(&self, event: InputEvent, at: Instant) {
        if let Some(tx) = &self.tx {
            let _ = tx.send((at, Item::Event(event)));
        }
    }

    pub fn send_pad(&self, pad: PadData) {
        if let Some(tx) = &self.tx {
            let _ = tx.send((Instant::now(), Item::Pad(pad)));
        }
    }

    pub fn stats(&self) -> SenderSnapshot {
        self.stats.snapshot()
    }

    pub fn stop(&mut self) {
        self.tx.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for InputSender {
    fn drop(&mut self) {
        self.stop();
    }
}

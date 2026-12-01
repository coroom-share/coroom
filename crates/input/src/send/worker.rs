use super::*;

pub(super) struct Worker {
    pub(super) link: Arc<dyn InputLink>,
    pub(super) cipher: Arc<Mutex<InputCipher>>,
    pub(super) stats: Arc<SenderStats>,
    pub(super) plain: Box<[u8; MAX_PACKET_BYTES]>,
    pub(super) sealed: Vec<u8>,
    pub(super) state: InputState,
    pub(super) changed_at: Option<Instant>,
    pub(super) repeated: usize,
    pub(super) carrying_change: bool,
    pub(super) last_sent: Option<Instant>,
    pub(super) edges: VecDeque<PendingEdge>,
    pub(super) edge_first: u16,
    pub(super) outgoing: Vec<InputEvent>,
    pub(super) reports: Vec<(u8, Vec<u8>)>,
    pub(super) report_at: Option<Instant>,
    pub(super) report_repeated: usize,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PendingEdge {
    pub(super) event: InputEvent,
    pub(super) sent: usize,
    pub(super) first_sent: Option<Instant>,
}

impl PendingEdge {
    pub(super) fn done(&self, now: Instant) -> bool {
        let last = REPEATS[REPEATS.len() - 1];
        self.sent > REPEATS.len()
            && self
                .first_sent
                .is_some_and(|first| now.saturating_duration_since(first) >= last)
    }
}

impl Worker {
    pub(super) fn send_message(&mut self, pads: Vec<PadData>) {
        let count = pads.len() as u64;
        let mut cipher = self.cipher.lock().unwrap_or_else(PoisonError::into_inner);
        let seq = cipher.next_seq(Channel::Stream);
        let Ok(seq32) = u32::try_from(seq) else {
            self.stats.errors.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let message = InputMessage { seq: seq32, pads };
        let result = message
            .to_bytes()
            .map_err(|err| err.to_string())
            .and_then(|plain| {
                self.sealed.clear();
                cipher
                    .seal(Channel::Stream, seq, &plain, &mut self.sealed)
                    .map_err(|err| err.to_string())
            })
            .and_then(|()| stream_frame(&self.sealed).map_err(|err| err.to_string()));
        drop(cipher);
        match result.and_then(|frame| {
            let bytes = frame.len() as u64;
            self.link.send_stream(frame).map(|()| bytes)
        }) {
            Ok(bytes) => {
                self.stats.messages.fetch_add(1, Ordering::Relaxed);
                self.stats.events.fetch_add(count, Ordering::Relaxed);
                self.stats.bytes.fetch_add(bytes, Ordering::Relaxed);
            }
            Err(err) => {
                debug!(error = %err, "could not send an input message");
                self.stats.errors.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub(super) fn accept(&mut self, batch: &mut Batch, at: Instant, item: Item) {
        match item {
            Item::Event(event) => {
                if let InputEvent::GamepadDisconnected { slot } = event {
                    self.reports.retain(|(kept, _)| *kept != slot);
                }
                self.state.apply(&event);
                if !event.is_continuous() {
                    self.changed_at = Some(at);
                    self.repeated = 0;
                    self.carrying_change = true;
                }
                if !batch.push(event, at, &self.stats) {
                    self.send_batch(batch, Instant::now());
                    batch.push(event, at, &self.stats);
                }
                if !event.is_continuous() {
                    self.edges.push_back(PendingEdge {
                        event,
                        sent: 0,
                        first_sent: None,
                    });
                }
            }
            Item::Pad(PadData::Report { slot, data }) => {
                match self.reports.iter_mut().find(|(kept, _)| *kept == slot) {
                    Some((_, last)) => {
                        last.clear();
                        last.extend_from_slice(&data);
                    }
                    None => self.reports.push((slot, data.clone())),
                }
                self.report_at = Some(at);
                self.report_repeated = 0;
                if batch.pads_full(data.len()) {
                    self.send_batch(batch, Instant::now());
                }
                batch.push_pad(PadData::Report { slot, data }, at);
            }
            Item::Pad(pad @ PadData::Device { .. }) => self.send_message(vec![pad]),
        }
    }

    pub(super) fn next_repeat(&self) -> Option<Instant> {
        let changed = self.changed_at?;
        REPEATS.get(self.repeated).map(|delay| changed + *delay)
    }

    pub(super) fn next_keepalive(&self) -> Option<Instant> {
        let period = if self.state.any_pressed() {
            KEEPALIVE_PRESSED
        } else {
            KEEPALIVE_IDLE
        };
        self.last_sent.map(|at| at + period)
    }

    pub(super) fn next_report_repeat(&self) -> Option<Instant> {
        let last = self.report_at?;
        REPORT_REPEATS
            .get(self.report_repeated)
            .map(|delay| last + *delay)
    }

    pub(super) fn next_resend(&self) -> Option<Instant> {
        [
            self.next_repeat(),
            self.next_keepalive(),
            self.next_report_repeat(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub(super) fn run(mut self, rx: &Receiver<(Instant, Item)>) {
        let mut batch = Batch::default();
        let mut last_batch: Option<Instant> = None;
        loop {
            let now = Instant::now();
            let due = last_batch.map(|at| at + BATCH_INTERVAL);
            let mut wake = self.next_resend();
            if !batch.is_empty() {
                let batch_due = if batch.urgent {
                    now
                } else {
                    due.unwrap_or(now)
                };
                wake = Some(wake.map_or(batch_due, |wake| wake.min(batch_due)));
            }
            let wait = wake.map_or(Duration::from_millis(250), |wake| {
                wake.saturating_duration_since(now)
            });
            match rx.recv_timeout(wait) {
                Ok((at, item)) => {
                    self.accept(&mut batch, at, item);
                    while let Ok((at, item)) = rx.try_recv() {
                        self.accept(&mut batch, at, item);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    if !batch.is_empty() {
                        self.send_batch(&mut batch, Instant::now());
                    }
                    return;
                }
            }
            let now = Instant::now();
            if !batch.is_empty() {
                if batch.urgent || due.is_none_or(|due| now >= due) {
                    last_batch = Some(now);
                    self.send_batch(&mut batch, now);
                }
            } else if self.next_resend().is_some_and(|at| at <= now) {
                last_batch = Some(now);
                self.send_batch(&mut batch, now);
            }
        }
    }
}

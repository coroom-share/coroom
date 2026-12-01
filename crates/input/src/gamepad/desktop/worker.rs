use super::*;

pub(super) struct Worker<'a> {
    pub(super) motors: SlotMotors,
    pub(super) shared: &'a Shared,
    pub(super) listed: Vec<Listed>,
    pub(super) connected: Vec<Connected>,
    pub(super) hid: Vec<HidController>,
    pub(super) heard: Vec<(Source, Instant)>,
    pub(super) assessed: Option<Vec<Assessed>>,
    pub(super) rescan: bool,
    pub(super) unplugged: bool,
    pub(super) seen_rescan: u64,
    pub(super) scanned: Instant,
    pub(super) kinds: BTreeMap<PadKey, PadKind>,
    pub(super) publish: bool,
    pub(super) announced: Option<(u8, Source)>,
    pub(super) raw: Option<RawPad>,
    pub(super) axes: AxisFilter,
    pub(super) active: Option<Source>,
    pub(super) repick: bool,
    pub(super) seen_generation: u64,
    pub(super) last_axes: Option<Instant>,
    pub(super) last_outputs: Instant,
    pub(super) rumble: Option<PadRumble>,
    pub(super) last_rumble: Instant,
    pub(super) last_declared: Instant,
    pub(super) raw_deaths: u32,
    pub(super) revive: bool,
    pub(super) paused: bool,
    #[cfg(any(
        all(target_os = "linux", feature = "linux-portal"),
        target_os = "windows"
    ))]
    pub(super) hid_seen: Option<HidSeen>,
    #[cfg(any(
        all(target_os = "linux", feature = "linux-portal"),
        target_os = "windows"
    ))]
    pub(super) last_scan: Instant,
    pub(super) gilrs: Gilrs,
}

pub(super) fn run(shared: &Shared) {
    let gilrs = match gilrs_builder().build() {
        Ok(gilrs) => gilrs,
        Err(gilrs::Error::NotImplemented(dummy)) => {
            warn!("gamepads are not available on this platform");
            *shared.error.lock().unwrap_or_else(PoisonError::into_inner) =
                Some("this system does not allow reading gamepads".to_owned());
            dummy
        }
        Err(err) => {
            warn!(error = %err, "could not read the gamepads");
            *shared.error.lock().unwrap_or_else(PoisonError::into_inner) = Some(err.to_string());
            return;
        }
    };
    let mut worker = Worker::new(shared, gilrs);
    while !shared.stop.load(Ordering::Acquire) {
        worker.round();
    }
}

impl<'a> Worker<'a> {
    fn new(shared: &'a Shared, gilrs: Gilrs) -> Self {
        let listed = gilrs
            .gamepads()
            .map(|(id, _)| (id, key_of(&gilrs, id), looks_of(&gilrs, id)))
            .collect();
        Self {
            motors: SlotMotors::new(),
            shared,
            listed,
            connected: Vec::new(),
            hid: Vec::new(),
            heard: Vec::new(),
            assessed: None,
            rescan: true,
            unplugged: false,
            seen_rescan: shared.rescan.load(Ordering::Acquire),
            scanned: Instant::now(),
            kinds: BTreeMap::new(),
            publish: true,
            announced: None,
            raw: None,
            axes: AxisFilter::default(),
            active: None,
            repick: true,
            seen_generation: shared.generation.load(Ordering::Acquire),
            last_axes: None,
            last_outputs: Instant::now(),
            rumble: None,
            last_rumble: Instant::now(),
            last_declared: Instant::now(),
            raw_deaths: 0,
            revive: false,
            paused: false,
            #[cfg(any(
                all(target_os = "linux", feature = "linux-portal"),
                target_os = "windows"
            ))]
            hid_seen: None,
            #[cfg(any(
                all(target_os = "linux", feature = "linux-portal"),
                target_os = "windows"
            ))]
            last_scan: Instant::now() - HID_SCAN,
            gilrs,
        }
    }

    fn round(&mut self) {
        let now = Instant::now();
        let axes_due = self.last_axes.map_or(now, |at| at + PERIOD);
        let wake = if self.axes.has_pending() {
            axes_due
        } else {
            now + IDLE_POLL
        };
        self.drain_events(wake.saturating_duration_since(now));
        if self.announced.is_some()
            && self
                .raw
                .as_ref()
                .is_some_and(|raw| raw.dead.load(Ordering::Acquire))
        {
            self.raw_deaths += 1;
            self.rescan = true;
            self.revive = true;
            self.announced = None;
        }
        #[cfg(any(
            all(target_os = "linux", feature = "linux-portal"),
            target_os = "windows"
        ))]
        self.trace_hid();
        self.scan();
        self.reannounce();
        self.apply_pause();
        self.publish_pads();
        self.periodic(axes_due);
    }
}

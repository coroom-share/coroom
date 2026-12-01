use super::*;

pub(super) struct EiDevice {
    pub(super) device: reis::event::Device,
    pub(super) resumed: bool,
    pub(super) text: Option<TextKeymap>,
    pub(super) keyboard: KeyboardState,
}

impl EiDevice {
    pub(super) fn new(device: reis::event::Device) -> Self {
        let text = device.keymap().and_then(|keymap| {
            if keymap.type_ != ei::keyboard::KeymapType::Xkb {
                return None;
            }
            TextKeymap::from_fd(&keymap.fd, keymap.size)
                .inspect_err(|err| warn!("EI: the keyboard keymap is no good for text: {err}"))
                .ok()
        });
        if device.has_capability(DeviceCapability::Keyboard) {
            debug!(
                name = ?device.name(),
                groups = text.as_ref().map(TextKeymap::groups),
                "EI: keyboard (layouts of its XKB keymap)"
            );
        }
        Self {
            device,
            resumed: false,
            text,
            keyboard: KeyboardState::default(),
        }
    }
}

impl PartialEq for EiDevice {
    fn eq(&self, other: &Self) -> bool {
        self.device == other.device
    }
}

#[derive(Default)]
pub(super) struct EiState {
    pub(super) devices: Vec<EiDevice>,
    pub(super) connection: Option<reis::event::Connection>,
    pub(super) sequence: u32,
    pub(super) disconnected: Option<String>,
}

pub(super) struct EiInput {
    pub(super) context: ei::Context,
    pub(super) state: Arc<Mutex<EiState>>,
    pub(super) area: PointerArea,
    pub(super) window: Mutex<WindowPointer>,
    pub(super) host_cursor: Mutex<Option<(u16, u16)>>,
    pub(super) last_point: Mutex<Option<(f64, f64)>>,
    pub(super) _portal: Option<PortalGuard>,
}

impl EiInput {
    pub(super) fn connect(
        fd: OwnedFd,
        area: PointerArea,
        portal: Option<PortalGuard>,
    ) -> Result<EiInput, String> {
        let context = ei::Context::new(UnixStream::from(fd))
            .map_err(|err| format!("invalid EI socket: {err}"))?;
        let state = Arc::new(Mutex::new(EiState::default()));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let thread_context = context.clone();
        let thread_state = Arc::clone(&state);
        thread::Builder::new()
            .name("ei".into())
            .spawn(move || ei_loop(&thread_context, &thread_state, &ready_tx))
            .map_err(|err| format!("could not create the EI thread: {err}"))?;
        match ready_rx.recv_timeout(EI_DEVICE_WAIT) {
            Ok(Ok(())) => {}
            Ok(Err(err)) => return Err(err),
            Err(_) => warn!("EI: no device ready yet; still waiting"),
        }
        Ok(EiInput {
            context,
            state,
            area,
            window: Mutex::new(WindowPointer::default()),
            host_cursor: Mutex::new(None),
            last_point: Mutex::new(None),
            _portal: portal,
        })
    }

    pub(super) fn inject_many(
        &self,
        events: &[InputEvent],
        strokes: &[Typing],
    ) -> Result<(), InputError> {
        let state = lock(&self.state);
        if let Some(reason) = &state.disconnected {
            return Err(InputError::Backend(format!(
                "the compositor closed the EI connection: {reason}"
            )));
        }
        let serial = state
            .connection
            .as_ref()
            .map_or(0, reis::event::Connection::serial);
        let time = monotonic_us();
        let mut strokes = strokes.iter();
        let expanded = self.with_relative(&state, events);
        let events = expanded.as_deref().unwrap_or(events);
        let touched = all_or_nothing(
            events,
            |event| Self::target(&state, &self.area, event),
            |device, event| match event {
                InputEvent::Text { .. } => {
                    if let Some(stroke) = strokes.next() {
                        Self::type_text(&device.device, stroke, serial, time);
                    }
                }
                _ => self.queue(&device.device, event),
            },
        )?;
        if touched.is_empty() {
            return Ok(());
        }
        let mut touched = touched;
        if expanded.is_some()
            && let Some(relative) = Self::device(&state, DeviceCapability::Pointer)
        {
            touched.sort_by_key(|device| !std::ptr::eq(*device, relative));
        }
        for device in touched {
            device.device.device().frame(serial, time);
        }
        self.context
            .flush()
            .map_err(|err| InputError::Backend(format!("could not write to EI: {err}")))
    }
}

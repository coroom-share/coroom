use super::*;

pub(super) struct Shared {
    pub(super) writer: UnixStream,
    pub(super) pending: VecDeque<(u32, u32)>,
    pub(super) queued: VecDeque<Vec<u8>>,
    pub(super) last_input: Option<Vec<u8>>,
}

impl Shared {
    pub(super) fn send(&mut self, message: &[u8]) -> std::io::Result<()> {
        self.writer.write_all(message)
    }
}

pub struct UsbPad {
    pub(super) shared: Arc<Mutex<Shared>>,
    pub(super) stream: UnixStream,
    pub(super) reader: Option<JoinHandle<()>>,
    pub(super) outputs: Receiver<Vec<u8>>,
    pub(super) port: u32,
    pub(super) slot: u8,
    pub(super) reports: u32,
}

impl std::fmt::Debug for UsbPad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UsbPad")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl UsbPad {
    pub fn attach(slot: u8, device: &GamepadDevice) -> Result<UsbPad, InputError> {
        Self::attach_at(Path::new(VHCI_PATH), None, slot, device)
    }

    pub(super) fn attach_at(
        vhci: &Path,
        helper: Option<&Path>,
        slot: u8,
        device: &GamepadDevice,
    ) -> Result<UsbPad, InputError> {
        let model = UsbModel::new(device)?;
        let (ours, kernel) = UnixStream::pair()
            .map_err(|err| InputError::Backend(format!("virtual USB: socket: {err}")))?;
        let devid = (1u32 << 16) | u32::from(slot);
        let speed = model.speed();
        crate::hid_trace!(
            slot,
            speed,
            vendor = format_args!("{:04x}", device.vendor),
            product = format_args!("{:04x}", device.product),
            bcd_device = format_args!("{:04x}", device.version),
            name = %device.name,
            "virtual USB: attaching to vhci-hcd"
        );
        let port = match helper {
            Some(socket) => attach_by_helper(socket, &kernel, devid, speed)?,
            None => match attach_direct(vhci, &kernel, devid, speed) {
                Ok(port) => port,
                Err(err)
                    if matches!(
                        err.kind(),
                        ErrorKind::ReadOnlyFilesystem | ErrorKind::PermissionDenied
                    ) =>
                {
                    match helper_socket().filter(|socket| socket.exists()) {
                        Some(socket) => attach_by_helper(&socket, &kernel, devid, speed)?,
                        None => return Err(vhci_error(&err)),
                    }
                }
                Err(err) => return Err(vhci_error(&err)),
            },
        };
        drop(kernel);
        let reader_stream = ours
            .try_clone()
            .map_err(|err| InputError::Backend(format!("virtual USB: socket: {err}")))?;
        let shared = Arc::new(Mutex::new(Shared {
            writer: ours
                .try_clone()
                .map_err(|err| InputError::Backend(format!("virtual USB: socket: {err}")))?,
            pending: VecDeque::new(),
            queued: VecDeque::new(),
            last_input: None,
        }));
        let (tx, outputs) = unbounded();
        let reader = {
            let shared = Arc::clone(&shared);
            thread::Builder::new()
                .name("usbip".into())
                .spawn(move || serve(reader_stream, &model, &shared, &tx, slot))
                .map_err(|err| InputError::Backend(format!("usbip thread: {err}")))?
        };
        info!(slot, port, name = %device.name, "raw gamepad as virtual USB");
        Ok(UsbPad {
            shared,
            stream: ours,
            reader: Some(reader),
            outputs,
            port,
            slot,
            reports: 0,
        })
    }

    pub fn input(&mut self, data: &[u8]) -> Result<(), InputError> {
        if self.reports < crate::hidtrace::REPORTS {
            self.reports += 1;
            crate::hid_trace!(slot = self.slot, n = self.reports, data = %crate::hidtrace::hex(data), "virtual USB: input report");
        }
        let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        shared.last_input = Some(data.to_vec());
        if let Some((seqnum, length)) = shared.pending.pop_front() {
            let len = data.len().min(length as usize);
            let message = ret_submit(seqnum, 0, &data[..len], len as u32);
            shared
                .send(&message)
                .map_err(|err| InputError::Backend(format!("virtual USB: {err}")))
        } else {
            if shared.queued.len() >= MAX_QUEUED {
                shared.queued.pop_front();
            }
            shared.queued.push_back(data.to_vec());
            Ok(())
        }
    }

    pub fn take_outputs(&self) -> Vec<Vec<u8>> {
        self.outputs.try_iter().collect()
    }
}

impl Drop for UsbPad {
    fn drop(&mut self) {
        crate::hid_trace!(slot = self.slot, port = self.port, "virtual USB: detached");
        let _ = self.stream.shutdown(Shutdown::Both);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

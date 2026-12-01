use super::*;

pub(super) const FEATURE_LEN: usize = hid::MAX_REPORT_BYTES;
pub(super) const HIDIOCGFEATURE: rustix::ioctl::Opcode =
    rustix::ioctl::opcode::read_write::<[u8; FEATURE_LEN]>(b'H', 0x07);

#[derive(Debug)]
pub struct HidrawDevice {
    pub(super) file: File,
}

impl HidrawDevice {
    pub fn open(node: &Path) -> Result<HidrawDevice, InputError> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(node)
            .map(|file| HidrawDevice { file })
            .map_err(|err| match err.kind() {
                ErrorKind::PermissionDenied | ErrorKind::NotFound => InputError::PermissionDenied,
                _ => InputError::Backend(format!("{}: {err}", node.display())),
            })
    }

    #[allow(unsafe_code)]
    pub fn read_features(&self, summary: &HidSummary) -> Vec<(u8, Vec<u8>)> {
        summary
            .features
            .iter()
            .filter_map(|(id, len)| {
                let mut buffer = [0u8; FEATURE_LEN];
                buffer[0] = *id;
                let ioctl =
                    unsafe { rustix::ioctl::Updater::<HIDIOCGFEATURE, _>::new(&mut buffer) };
                unsafe { rustix::ioctl::ioctl(&self.file, ioctl) }.ok()?;
                Some((*id, buffer[..(*len).min(FEATURE_LEN)].to_vec()))
            })
            .collect()
    }

    pub fn try_clone(&self) -> Result<HidrawDevice, InputError> {
        self.file
            .try_clone()
            .map(|file| HidrawDevice { file })
            .map_err(|err| InputError::Backend(format!("hidraw: {err}")))
    }

    pub fn read_report(
        &mut self,
        buffer: &mut [u8],
        timeout_ms: u32,
    ) -> Result<Option<usize>, InputError> {
        let mut fds = [rustix::event::PollFd::new(
            &self.file,
            rustix::event::PollFlags::IN,
        )];
        let timeout = rustix::time::Timespec {
            tv_sec: i64::from(timeout_ms / 1000),
            tv_nsec: i64::from(timeout_ms % 1000) * 1_000_000,
        };
        match rustix::event::poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(rustix::io::Errno::INTR) => return Ok(None),
            Ok(_) => {}
            Err(err) => return Err(InputError::Backend(format!("hidraw: {err}"))),
        }
        match self.file.read(buffer) {
            Ok(0) => Err(InputError::Backend("the gamepad disconnected".to_owned())),
            Ok(read) => Ok(Some(read)),
            Err(err) if err.kind() == ErrorKind::WouldBlock => Ok(None),
            Err(err) => Err(InputError::Backend(format!("hidraw: {err}"))),
        }
    }

    pub fn write_output(&mut self, data: &[u8]) -> Result<(), InputError> {
        self.file
            .write_all(data)
            .map_err(|err| InputError::Backend(format!("hidraw: {err}")))
    }
}

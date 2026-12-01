use super::*;

pub struct HidwinDevice {
    device: HidDevice,
    path: CString,
}

impl std::fmt::Debug for HidwinDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HidwinDevice")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl HidwinDevice {
    pub fn open(info: &HidwinInfo) -> Result<HidwinDevice, InputError> {
        let api = HidApi::new().map_err(backend)?;
        let device = api.open_path(&info.path).map_err(|err| {
            crate::hid_trace!(error = %err, path = %info.path.to_string_lossy(), "the collection was not opened");
            InputError::PermissionDenied
        })?;
        crate::hid_trace!(
            path = %info.path.to_string_lossy(),
            vendor = format_args!("{:04x}", info.vendor),
            product = format_args!("{:04x}", info.product),
            "collection opened raw"
        );
        Ok(HidwinDevice {
            device,
            path: info.path.clone(),
        })
    }

    pub fn read_features(&self, summary: &HidSummary) -> Vec<(u8, Vec<u8>)> {
        summary
            .features
            .iter()
            .filter_map(|(id, len)| {
                let mut buffer = vec![0u8; (*len).clamp(1, hid::MAX_REPORT_BYTES)];
                buffer[0] = *id;
                let read = self.device.get_feature_report(&mut buffer).ok()?;
                buffer.truncate(read.min(buffer.len()));
                (!buffer.is_empty()).then_some((*id, buffer))
            })
            .collect()
    }

    pub fn try_clone(&self) -> Result<HidwinDevice, InputError> {
        let api = HidApi::new().map_err(backend)?;
        let device = api.open_path(&self.path).map_err(backend)?;
        Ok(HidwinDevice {
            device,
            path: self.path.clone(),
        })
    }

    pub fn read_report(
        &mut self,
        buffer: &mut [u8],
        timeout_ms: u32,
    ) -> Result<Option<usize>, InputError> {
        let timeout = i32::try_from(timeout_ms).unwrap_or(i32::MAX);
        match self.device.read_timeout(buffer, timeout) {
            Ok(0) => Ok(None),
            Ok(read) => Ok(Some(read)),
            Err(err) => Err(backend(err)),
        }
    }

    pub fn write_output(&mut self, data: &[u8]) -> Result<(), InputError> {
        self.device.write(data).map(|_| ()).map_err(backend)
    }
}

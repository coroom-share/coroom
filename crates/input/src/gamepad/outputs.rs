use super::*;

pub trait OutputWriter: Send {
    fn write_output(&mut self, data: &[u8]) -> Result<(), InputError>;
}

pub fn usb_name(manufacturer: Option<&str>, product: Option<&str>) -> String {
    let parts: Vec<&str> = [manufacturer, product]
        .into_iter()
        .flatten()
        .map(|part| part.trim_matches(|c: char| c.is_whitespace() || c == '\0'))
        .filter(|part| !part.is_empty())
        .collect();
    parts.join(" ")
}

pub struct PadOutputs {
    writer: Box<dyn OutputWriter>,
    summary: HidSummary,
    name: String,
    help: &'static str,
    written: u64,
    failed: u64,
    warned: bool,
}

impl std::fmt::Debug for PadOutputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PadOutputs")
            .field("name", &self.name)
            .field("written", &self.written)
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

impl PadOutputs {
    pub fn new(
        writer: Box<dyn OutputWriter>,
        summary: HidSummary,
        name: &str,
        help: &'static str,
    ) -> Self {
        Self {
            writer,
            summary,
            name: name.to_owned(),
            help,
            written: 0,
            failed: 0,
            warned: false,
        }
    }

    pub fn deliver(&mut self, slot: u8, outputs: impl IntoIterator<Item = (u8, Vec<u8>)>) {
        for (out_slot, data) in outputs {
            if out_slot != slot || data.is_empty() {
                continue;
            }
            let data = self.summary.fit_output(&data);
            let result = self.writer.write_output(&data);
            if self.written + self.failed < u64::from(crate::hidtrace::OUTPUTS) || result.is_err() {
                crate::hid_trace!(
                    slot,
                    ok = result.is_ok(),
                    error = ?result.as_ref().err(),
                    data = %crate::hidtrace::hex(&data),
                    "host output written to the gamepad"
                );
            }
            match result {
                Ok(()) => {
                    if self.written == 0 {
                        debug!(name = %self.name, report = data[0], "first host output written to the gamepad");
                    }
                    self.written += 1;
                }
                Err(err) => {
                    self.failed += 1;
                    if !std::mem::replace(&mut self.warned, true) {
                        warn!(
                            error = %err,
                            report = data[0],
                            "gamepad \"{}\" does not accept the host output reports: its \
                             rumble and lights do not arrive; {}",
                            self.name,
                            self.help
                        );
                    } else {
                        debug!(error = %err, "output report to the gamepad");
                    }
                }
            }
        }
    }

    pub fn counts(&self) -> (u64, u64) {
        (self.written, self.failed)
    }

    pub fn warned(&self) -> bool {
        self.warned
    }
}

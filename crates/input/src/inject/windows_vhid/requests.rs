use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XusbState {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

impl XusbState {
    pub fn to_bytes(&self) -> [u8; size::XUSB_STATE] {
        let mut out = [0u8; size::XUSB_STATE];
        out[0..2].copy_from_slice(&self.buttons.to_le_bytes());
        out[2] = self.left_trigger;
        out[3] = self.right_trigger;
        out[4..6].copy_from_slice(&self.thumb_lx.to_le_bytes());
        out[6..8].copy_from_slice(&self.thumb_ly.to_le_bytes());
        out[8..10].copy_from_slice(&self.thumb_rx.to_le_bytes());
        out[10..12].copy_from_slice(&self.thumb_ry.to_le_bytes());
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadSpec {
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub descriptor: Vec<u8>,
    pub neutral: Vec<u8>,
    pub features: Vec<Vec<u8>>,
}

impl PadSpec {
    pub fn generic() -> Self {
        Self {
            vendor: 0,
            product: 0,
            version: 0x0100,
            descriptor: GENERIC_DESCRIPTOR.to_vec(),
            neutral: PadReport::neutral().to_bytes().to_vec(),
            features: Vec::new(),
        }
    }
}

pub(super) fn too_big(what: &str) -> InputError {
    InputError::Backend(format!(
        "virtual gamepad: {what} does not fit in the driver"
    ))
}

pub fn create_request(pad: u8, spec: &PadSpec) -> Result<Vec<u8>, InputError> {
    if pad >= DRIVER_PADS {
        return Err(InputError::NoSuchSlot(pad + 1));
    }
    if spec.descriptor.is_empty() || spec.descriptor.len() > hid::MAX_DESCRIPTOR {
        return Err(too_big("the descriptor"));
    }
    if spec.neutral.len() > MAX_REPORT {
        return Err(too_big("the rest report"));
    }
    if spec.features.len() > MAX_FEATURES
        || spec
            .features
            .iter()
            .any(|feature| feature.is_empty() || feature.len() > MAX_REPORT)
    {
        return Err(too_big("some feature report"));
    }
    let mut features = Vec::new();
    for feature in &spec.features {
        features.extend_from_slice(&(feature.len() as u16).to_le_bytes());
        features.extend_from_slice(feature);
    }
    if features.len() > MAX_FEATURE_BYTES + 2 * MAX_FEATURES {
        return Err(too_big("the feature reports"));
    }
    let mut out = Vec::with_capacity(
        size::CREATE + spec.descriptor.len() + spec.neutral.len() + features.len(),
    );
    out.extend_from_slice(&[pad, 0]);
    out.extend_from_slice(&spec.vendor.to_le_bytes());
    out.extend_from_slice(&spec.product.to_le_bytes());
    out.extend_from_slice(&spec.version.to_le_bytes());
    out.extend_from_slice(&(spec.descriptor.len() as u16).to_le_bytes());
    out.extend_from_slice(&(spec.neutral.len() as u16).to_le_bytes());
    out.extend_from_slice(&(features.len() as u16).to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&spec.descriptor);
    out.extend_from_slice(&spec.neutral);
    out.extend_from_slice(&features);
    Ok(out)
}

pub fn input_request(pad: u8, report: &[u8]) -> Result<Vec<u8>, InputError> {
    if pad >= DRIVER_PADS {
        return Err(InputError::NoSuchSlot(pad + 1));
    }
    if report.is_empty() || report.len() > MAX_REPORT {
        return Err(too_big("the report"));
    }
    let mut out = Vec::with_capacity(size::INPUT + report.len());
    out.extend_from_slice(&[pad, 0]);
    out.extend_from_slice(&(report.len() as u16).to_le_bytes());
    out.extend_from_slice(report);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverOutput {
    pub pad: u8,
    pub kind: u8,
    pub report_id: u8,
    pub data: Vec<u8>,
}

pub fn parse_output(bytes: &[u8]) -> Result<Option<DriverOutput>, InputError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let bad = || InputError::Backend("virtual gamepad: the driver returned a broken output".into());
    if bytes.len() < size::OUTPUT_HEADER {
        return Err(bad());
    }
    let len = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    if len > MAX_REPORT || bytes.len() != size::OUTPUT_HEADER + len || bytes[0] >= DRIVER_PADS {
        return Err(bad());
    }
    Ok(Some(DriverOutput {
        pad: bytes[0],
        kind: bytes[1],
        report_id: bytes[2],
        data: bytes[size::OUTPUT_HEADER..].to_vec(),
    }))
}

pub fn normalize_output(summary: &HidSummary, report_id: u8, data: &[u8]) -> Vec<u8> {
    let id = if summary.report_ids { report_id } else { 0 };
    let has_prefix = match summary.output_len(id) {
        Some(len) if data.len() == len => data.first() == Some(&id),
        Some(len) if data.len() + 1 == len => false,
        _ if summary.report_ids => report_id != 0 && data.first() == Some(&report_id),
        _ => data.len() == summary.max_output + 1 && data.first() == Some(&0),
    };
    if has_prefix {
        summary.fit_output(data)
    } else {
        let mut out = Vec::with_capacity(data.len() + 1);
        out.push(id);
        out.extend_from_slice(data);
        summary.fit_output(&out)
    }
}

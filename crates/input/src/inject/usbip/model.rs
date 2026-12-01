use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbModel {
    device: Vec<u8>,
    config: Vec<u8>,
    hid: Vec<u8>,
    report: Vec<u8>,
    product: Vec<u8>,
    features: BTreeMap<u8, Vec<u8>>,
    report_ids: bool,
    speed: u32,
}

impl UsbModel {
    pub fn new(device: &GamepadDevice) -> Result<UsbModel, InputError> {
        let GamepadTransport::Hid {
            descriptor,
            features,
        } = &device.transport
        else {
            return Err(InputError::Backend(
                "virtual USB only for HID gamepads".to_owned(),
            ));
        };
        let summary = hid::parse(descriptor)
            .map_err(|err| InputError::Backend(format!("virtual USB: descriptor: {err:?}")))?;
        let biggest = summary.max_input.max(summary.max_output).max(1);
        let (speed, packet, interval) = if biggest <= 64 {
            (SPEED_FULL, 64u16, 1u8)
        } else {
            (SPEED_HIGH, biggest.min(1024) as u16, 4u8)
        };
        let [vid_lo, vid_hi] = device.vendor.to_le_bytes();
        let [pid_lo, pid_hi] = device.product.to_le_bytes();
        let [bcd_lo, bcd_hi] = device.version.to_le_bytes();
        let device_descriptor = vec![
            18,
            1,
            0x00,
            0x02,
            0,
            0,
            0,
            64,
            vid_lo,
            vid_hi,
            pid_lo,
            pid_hi,
            bcd_lo,
            bcd_hi,
            0,
            PRODUCT_STRING,
            0,
            1,
        ];
        let report_len = descriptor.len().min(usize::from(u16::MAX)) as u16;
        let [rd_lo, rd_hi] = report_len.to_le_bytes();
        let [hid_lo, hid_hi] = BCD_HID.to_le_bytes();
        let hid_descriptor = vec![9, 0x21, hid_lo, hid_hi, 0, 1, 0x22, rd_lo, rd_hi];
        let with_out = !summary.outputs.is_empty();
        let [mp_lo, mp_hi] = packet.to_le_bytes();
        let mut interface = vec![9, 4, 0, 0, if with_out { 2 } else { 1 }, 3, 0, 0, 0];
        interface.extend_from_slice(&hid_descriptor);
        interface.extend_from_slice(&[7, 5, 0x81, 3, mp_lo, mp_hi, interval]);
        if with_out {
            interface.extend_from_slice(&[7, 5, 0x01, 3, mp_lo, mp_hi, interval]);
        }
        let total = (9 + interface.len()) as u16;
        let [total_lo, total_hi] = total.to_le_bytes();
        let mut config = vec![9, 2, total_lo, total_hi, 1, 1, 0, 0x80, 250];
        config.extend_from_slice(&interface);
        Ok(UsbModel {
            device: device_descriptor,
            config,
            hid: hid_descriptor,
            report: descriptor.clone(),
            product: string_descriptor(&device.name),
            features: features.iter().cloned().collect(),
            report_ids: summary.report_ids,
            speed,
        })
    }

    pub fn speed(&self) -> u32 {
        self.speed
    }

    pub(super) fn output(&self, id: Option<u8>, data: &[u8]) -> Vec<u8> {
        match id {
            Some(0) | None if !self.report_ids => {
                let mut out = Vec::with_capacity(data.len() + 1);
                out.push(0);
                out.extend_from_slice(data);
                out
            }
            _ => data.to_vec(),
        }
    }

    pub fn interrupt_out(&self, data: &[u8]) -> Vec<u8> {
        self.output(None, data)
    }

    pub fn control(
        &self,
        setup: [u8; 8],
        data: &[u8],
        last_input: Option<&[u8]>,
    ) -> (Reply, Option<Vec<u8>>) {
        let kind = setup[0];
        let request = setup[1];
        let value = u16::from_le_bytes([setup[2], setup[3]]);
        let length = usize::from(u16::from_le_bytes([setup[6], setup[7]]));
        let [index, high] = value.to_le_bytes();
        let send = |bytes: &[u8]| Reply::Data(bytes[..bytes.len().min(length)].to_vec());
        let reply = match (kind, request) {
            (0x80, 6) => match high {
                1 => send(&self.device),
                2 => send(&self.config),
                3 if index == 0 => send(&[4, 3, 0x09, 0x04]),
                3 if index == PRODUCT_STRING => send(&self.product),
                _ => Reply::Stall,
            },
            (0x81, 6) => match high {
                0x21 => send(&self.hid),
                0x22 => send(&self.report),
                _ => Reply::Stall,
            },
            (0x80..=0x82, 0) => send(&[0, 0]),
            (0x80, 8) => send(&[1]),
            (0x81, 10) => send(&[0]),
            (0x00..=0x02, 1 | 3 | 5 | 9 | 11) => Reply::Ack,
            (0xa1, 1) => match high {
                1 => last_input.map_or(Reply::Stall, send),
                3 => match self.features.get(&index) {
                    Some(report) if index == 0 && !self.report_ids => {
                        send(report.get(1..).unwrap_or_default())
                    }
                    Some(report) => send(report),
                    None => Reply::Stall,
                },
                _ => Reply::Stall,
            },
            (0xa1, 2) => send(&[0]),
            (0xa1, 3) => send(&[1]),
            (0x21, 9) => {
                let output =
                    (high == 2 && !data.is_empty()).then(|| self.output(Some(index), data));
                return (Reply::Ack, output);
            }
            (0x21, 10 | 11) => Reply::Ack,
            _ => Reply::Stall,
        };
        (reply, None)
    }
}

pub(super) fn string_descriptor(text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().take(126).collect();
    let mut out = vec![(2 + units.len() * 2) as u8, 3];
    for unit in units {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

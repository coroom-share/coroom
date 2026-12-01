use super::*;

pub fn create2_event(device: &GamepadDevice, phys: &str, descriptor: &[u8]) -> Vec<u8> {
    let mut out = event(UHID_CREATE2);
    let req = 4;
    put_text(&mut out, req, 128, &device.name);
    put_text(&mut out, req + 128, 64, phys);
    let len = descriptor.len().min(DATA_MAX);
    put_u16(&mut out, req + 256, len as u16);
    put_u16(&mut out, req + 258, device.bus);
    put_u32(&mut out, req + 260, u32::from(device.vendor));
    put_u32(&mut out, req + 264, u32::from(device.product));
    put_u32(&mut out, req + 268, u32::from(device.version));
    out[req + 276..req + 276 + len].copy_from_slice(&descriptor[..len]);
    out
}

pub fn input2_event(data: &[u8]) -> Vec<u8> {
    let mut out = event(UHID_INPUT2);
    let len = data.len().min(DATA_MAX);
    put_u16(&mut out, 4, len as u16);
    out[6..6 + len].copy_from_slice(&data[..len]);
    out
}

pub fn get_report_reply(id: u32, result: Result<&[u8], u16>) -> Vec<u8> {
    let mut out = event(UHID_GET_REPORT_REPLY);
    put_u32(&mut out, 4, id);
    match result {
        Ok(data) => {
            let len = data.len().min(DATA_MAX);
            put_u16(&mut out, 10, len as u16);
            out[12..12 + len].copy_from_slice(&data[..len]);
        }
        Err(errno) => put_u16(&mut out, 8, errno),
    }
    out
}

pub fn set_report_reply(id: u32, errno: u16) -> Vec<u8> {
    let mut out = event(UHID_SET_REPORT_REPLY);
    put_u32(&mut out, 4, id);
    put_u16(&mut out, 8, errno);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Output(Vec<u8>),
    GetReport { id: u32, number: u8, kind: u8 },
    SetReport { id: u32, kind: u8, data: Vec<u8> },
    Other,
}

pub fn parse_request(event: &[u8]) -> Option<Request> {
    if event.len() < 4 {
        return None;
    }
    Some(match get_u32(event, 0) {
        UHID_OUTPUT if event.len() >= 4 + DATA_MAX + 3 => {
            let len = usize::from(get_u16(event, 4 + DATA_MAX)).min(DATA_MAX);
            if event[4 + DATA_MAX + 2] != OUTPUT_REPORT {
                return Some(Request::Other);
            }
            Request::Output(event[4..4 + len].to_vec())
        }
        UHID_GET_REPORT if event.len() >= 10 => Request::GetReport {
            id: get_u32(event, 4),
            number: event[8],
            kind: event[9],
        },
        UHID_SET_REPORT if event.len() >= 12 => {
            let len = usize::from(get_u16(event, 10))
                .min(DATA_MAX)
                .min(event.len() - 12);
            Request::SetReport {
                id: get_u32(event, 4),
                kind: event[9],
                data: event[12..12 + len].to_vec(),
            }
        }
        _ => Request::Other,
    })
}

pub(super) fn event_name(kind: u32) -> &'static str {
    match kind {
        UHID_START => "START",
        UHID_STOP => "STOP",
        UHID_OPEN => "OPEN",
        UHID_CLOSE => "CLOSE",
        UHID_OUTPUT => "OUTPUT",
        UHID_GET_REPORT => "GET_REPORT",
        UHID_SET_REPORT => "SET_REPORT",
        _ => "other",
    }
}

pub(super) fn trace_kernel_event(event: &[u8]) {
    if !crate::hidtrace::enabled() || event.len() < 4 {
        return;
    }
    let kind = get_u32(event, 0);
    match kind {
        UHID_START if event.len() >= 12 => {
            let flags = u64::from_ne_bytes(event[4..12].try_into().unwrap_or([0; 8]));
            crate::hid_trace!(
                event = "START",
                dev_flags = format_args!("{flags:#x}"),
                "kernel → uhid: a driver took the device"
            );
        }
        UHID_OUTPUT if event.len() >= 4 + DATA_MAX + 3 => {
            let len = usize::from(get_u16(event, 4 + DATA_MAX)).min(DATA_MAX);
            crate::hid_trace!(
                event = "OUTPUT",
                rtype = event[4 + DATA_MAX + 2],
                data = %crate::hidtrace::hex(&event[4..4 + len]),
                "kernel → uhid"
            );
        }
        UHID_GET_REPORT if event.len() >= 10 => {
            crate::hid_trace!(
                event = "GET_REPORT",
                id = get_u32(event, 4),
                rnum = event[8],
                rtype = event[9],
                "kernel → uhid"
            );
        }
        UHID_SET_REPORT if event.len() >= 12 => {
            let len = usize::from(get_u16(event, 10))
                .min(DATA_MAX)
                .min(event.len() - 12);
            crate::hid_trace!(
                event = "SET_REPORT",
                id = get_u32(event, 4),
                rnum = event[8],
                rtype = event[9],
                data = %crate::hidtrace::hex(&event[12..12 + len]),
                "kernel → uhid"
            );
        }
        _ => crate::hid_trace!(event = event_name(kind), kind, "kernel → uhid"),
    }
}

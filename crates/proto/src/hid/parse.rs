use std::collections::BTreeMap;

use super::{
    Application, HidError, HidSummary, MAX_DECLARED_REPORT_BYTES, MAX_DESCRIPTOR, MAX_PUSH,
};

const LONG_ITEM: u8 = 0xFE;

#[derive(Debug, Clone, Copy, Default)]
struct Globals {
    page: u16,
    report_size: u32,
    report_count: u32,
    report_id: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Input,
    Output,
    Feature,
}

pub fn parse(descriptor: &[u8]) -> Result<HidSummary, HidError> {
    if descriptor.is_empty() || descriptor.len() > MAX_DESCRIPTOR {
        return Err(HidError::Size(descriptor.len()));
    }
    let mut summary = HidSummary::default();
    let mut globals = Globals::default();
    let mut stack: Vec<Globals> = Vec::new();
    let mut usage: Option<(Option<u16>, u16)> = None;
    let mut depth = 0usize;
    let mut bits: BTreeMap<(Kind, u8), u64> = BTreeMap::new();
    let mut at = 0usize;
    while let Some(&prefix) = descriptor.get(at) {
        at += 1;
        if prefix == LONG_ITEM {
            let (Some(&size), Some(_tag)) = (descriptor.get(at), descriptor.get(at + 1)) else {
                return Err(HidError::Truncated);
            };
            at += 2 + usize::from(size);
            if at > descriptor.len() {
                return Err(HidError::Truncated);
            }
            continue;
        }
        let size = match prefix & 0x03 {
            3 => 4,
            n => usize::from(n),
        };
        let data = descriptor.get(at..at + size).ok_or(HidError::Truncated)?;
        at += size;
        let value = data
            .iter()
            .rev()
            .fold(0u32, |value, byte| (value << 8) | u32::from(*byte));
        let tag = prefix >> 4;
        match ((prefix >> 2) & 0x03, tag) {
            (0, 0x8 | 0x9 | 0xB) => {
                let report = match tag {
                    0x8 => Kind::Input,
                    0x9 => Kind::Output,
                    _ => Kind::Feature,
                };
                let add = u64::from(globals.report_size) * u64::from(globals.report_count);
                let total = bits.entry((report, globals.report_id)).or_default();
                *total = total.saturating_add(add);
                if *total > (MAX_DECLARED_REPORT_BYTES as u64) * 8 {
                    return Err(HidError::ReportTooLarge);
                }
                usage = None;
            }
            (0, 0xA) => {
                if depth == 0 && value == 0x01 {
                    let (page, id) = usage.unwrap_or((None, 0));
                    summary.applications.push(Application {
                        page: page.unwrap_or(globals.page),
                        usage: id,
                    });
                }
                depth += 1;
                usage = None;
            }
            (0, 0xC) => {
                depth = depth.checked_sub(1).ok_or(HidError::Collection)?;
                usage = None;
            }
            (1, 0x0) => globals.page = value as u16,
            (1, 0x7) => globals.report_size = value,
            (1, 0x8) => globals.report_id = value as u8,
            (1, 0x9) => globals.report_count = value,
            (1, 0xA) => {
                if stack.len() >= MAX_PUSH {
                    return Err(HidError::Stack);
                }
                stack.push(globals);
            }
            (1, 0xB) => globals = stack.pop().ok_or(HidError::Stack)?,
            (2, 0x0) => {
                let page = (size == 4).then_some((value >> 16) as u16);
                usage = Some((page, value as u16));
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(HidError::Collection);
    }
    summary.report_ids = bits.keys().any(|(_, id)| *id != 0);
    for ((report, id), total) in bits {
        let len = total.div_ceil(8) as usize + usize::from(id != 0);
        match report {
            Kind::Input => summary.max_input = summary.max_input.max(len),
            Kind::Output => {
                summary.max_output = summary.max_output.max(len);
                summary.outputs.push((id, len));
            }
            Kind::Feature => summary.features.push((id, len)),
        }
    }
    Ok(summary)
}

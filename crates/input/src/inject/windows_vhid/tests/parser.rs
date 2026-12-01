use super::*;

#[derive(Debug, Clone, Copy)]
pub(super) struct Field {
    pub(super) report_id: u8,
    pub(super) bit: usize,
    pub(super) size: usize,
    pub(super) usage_page: u16,
    pub(super) usage: Option<u16>,
    pub(super) logical_min: i32,
    pub(super) logical_max: i32,
    pub(super) flags: u32,
}

impl Field {
    pub(super) fn constant(&self) -> bool {
        self.flags & 1 != 0
    }
}

#[derive(Debug, Default)]
pub(super) struct Parsed {
    pub(super) fields: Vec<Field>,
    pub(super) outputs: Vec<Field>,
    pub(super) features: Vec<Field>,
    pub(super) applications: Vec<(u16, u16)>,
    pub(super) max_depth: usize,
}

pub(super) fn parse(descriptor: &[u8]) -> Parsed {
    let mut parsed = Parsed::default();
    let (mut usage_page, mut logical_min, mut logical_max) = (0u16, 0i32, 0i32);
    let (mut report_size, mut report_count, mut report_id) = (0usize, 0usize, 0u8);
    let mut usages: Vec<u16> = Vec::new();
    let (mut usage_min, mut usage_max) = (None::<u16>, None::<u16>);
    let mut bits: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut depth = 0usize;
    let mut at = 0;
    while at < descriptor.len() {
        let prefix = descriptor[at];
        assert_ne!(prefix, 0xFE, "long item at {at}");
        let size = [0, 1, 2, 4][usize::from(prefix & 3)];
        assert!(at + 1 + size <= descriptor.len(), "item cut at {at}");
        let data = &descriptor[at + 1..at + 1 + size];
        let unsigned = data
            .iter()
            .rev()
            .fold(0u32, |acc, byte| (acc << 8) | u32::from(*byte));
        let signed = match size {
            0 => 0,
            1 => i32::from(data[0] as i8),
            2 => i32::from(i16::from_le_bytes([data[0], data[1]])),
            _ => unsigned as i32,
        };
        let kind = (prefix >> 2) & 3;
        let tag = prefix >> 4;
        match (kind, tag) {
            (0, 0x8 | 0x9 | 0xB) => {
                let id_bits = if report_id == 0 { 0 } else { 8 };
                let cursor = bits.entry((tag, report_id)).or_insert(id_bits);
                for index in 0..report_count {
                    let usage = if !usages.is_empty() {
                        Some(usages[index.min(usages.len() - 1)])
                    } else {
                        usage_min.map(|min| {
                            let usage = min + index as u16;
                            assert!(usage <= usage_max.expect("Usage Maximum"));
                            usage
                        })
                    };
                    let list = match tag {
                        0x8 => &mut parsed.fields,
                        0x9 => &mut parsed.outputs,
                        _ => &mut parsed.features,
                    };
                    list.push(Field {
                        report_id,
                        bit: *cursor,
                        size: report_size,
                        usage_page,
                        usage,
                        logical_min,
                        logical_max,
                        flags: unsigned,
                    });
                    *cursor += report_size;
                }
            }
            (0, 0xA) => {
                if depth == 0 {
                    assert_eq!(unsigned, 1, "the outer collection is an application one");
                    parsed.applications.push((usage_page, usages[0]));
                }
                depth += 1;
                parsed.max_depth = parsed.max_depth.max(depth);
            }
            (0, 0xC) => depth = depth.checked_sub(1).expect("extra End Collection"),
            (1, 0x0) => usage_page = unsigned as u16,
            (1, 0x1) => logical_min = signed,
            (1, 0x2) => {
                logical_max = if logical_min < 0 {
                    signed
                } else {
                    unsigned as i32
                }
            }
            (1, 0x3..=0x6) => {}
            (1, 0x7) => report_size = unsigned as usize,
            (1, 0x8) => {
                report_id = unsigned as u8;
                assert_ne!(report_id, 0);
            }
            (1, 0x9) => report_count = unsigned as usize,
            (2, 0x0) => usages.push(unsigned as u16),
            (2, 0x1) => usage_min = Some(unsigned as u16),
            (2, 0x2) => usage_max = Some(unsigned as u16),
            other => panic!("unexpected HID item {other:?} at {at}"),
        }
        if kind == 0 {
            usages.clear();
            usage_min = None;
            usage_max = None;
        }
        at += 1 + size;
    }
    assert_eq!(depth, 0, "unclosed collections");
    parsed
}

pub(super) fn data_fields(parsed: &Parsed) -> Vec<Field> {
    parsed
        .fields
        .iter()
        .filter(|field| !field.constant())
        .copied()
        .collect()
}

pub(super) fn field(parsed: &Parsed, page: u16, usage: u16) -> Field {
    let found: Vec<Field> = data_fields(parsed)
        .into_iter()
        .filter(|field| field.usage_page == page && field.usage == Some(usage))
        .collect();
    assert_eq!(found.len(), 1, "usage {page:#x}:{usage:#x}");
    found[0]
}

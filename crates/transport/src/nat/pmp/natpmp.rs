use std::net::Ipv4Addr;

pub const NATPMP_EXTERNAL_REQUEST: [u8; 2] = [0, 0];

pub fn natpmp_map_request(internal: u16, suggested_external: u16, lifetime_s: u32) -> [u8; 12] {
    let mut out = [0u8; 12];
    out[1] = 1;
    out[4..6].copy_from_slice(&internal.to_be_bytes());
    out[6..8].copy_from_slice(&suggested_external.to_be_bytes());
    out[8..12].copy_from_slice(&lifetime_s.to_be_bytes());
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NatPmpResponse {
    External {
        result: u16,
        ip: Ipv4Addr,
    },
    Map {
        result: u16,
        internal: u16,
        external: u16,
        lifetime_s: u32,
    },
    Error {
        result: u16,
    },
}

pub fn parse_natpmp(bytes: &[u8]) -> Result<NatPmpResponse, String> {
    if bytes.len() < 8 {
        return Err(format!("NAT-PMP response of {} bytes", bytes.len()));
    }
    if bytes[0] != 0 {
        return Err(format!("NAT-PMP version {}", bytes[0]));
    }
    let result = u16::from_be_bytes([bytes[2], bytes[3]]);
    match bytes[1] {
        128 if bytes.len() >= 12 => Ok(NatPmpResponse::External {
            result,
            ip: Ipv4Addr::new(bytes[8], bytes[9], bytes[10], bytes[11]),
        }),
        129 if bytes.len() >= 16 => Ok(NatPmpResponse::Map {
            result,
            internal: u16::from_be_bytes([bytes[8], bytes[9]]),
            external: u16::from_be_bytes([bytes[10], bytes[11]]),
            lifetime_s: u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        }),
        _ if result != 0 => Ok(NatPmpResponse::Error { result }),
        other => Err(format!("NAT-PMP opcode {other}")),
    }
}

pub fn natpmp_result_text(code: u16) -> &'static str {
    match code {
        0 => "granted",
        1 => "unsupported version",
        2 => "not authorized (mappings disabled on the router)",
        3 => "network failure (the router has no external address)",
        4 => "no resources",
        5 => "unsupported opcode",
        _ => "unknown error",
    }
}

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4};

pub const PCP_VERSION: u8 = 2;
pub const PCP_OP_MAP: u8 = 1;
pub const PROTO_UDP: u8 = 17;

pub fn pcp_map_request(
    client: Ipv4Addr,
    nonce: &[u8; 12],
    internal: u16,
    suggested: SocketAddrV4,
    lifetime_s: u32,
) -> [u8; 60] {
    let mut out = [0u8; 60];
    out[0] = PCP_VERSION;
    out[1] = PCP_OP_MAP;
    out[4..8].copy_from_slice(&lifetime_s.to_be_bytes());
    out[8..24].copy_from_slice(&client.to_ipv6_mapped().octets());
    out[24..36].copy_from_slice(nonce);
    out[36] = PROTO_UDP;
    out[40..42].copy_from_slice(&internal.to_be_bytes());
    out[42..44].copy_from_slice(&suggested.port().to_be_bytes());
    out[44..60].copy_from_slice(&suggested.ip().to_ipv6_mapped().octets());
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcpMapResponse {
    pub result: u8,
    pub lifetime_s: u32,
    pub nonce: [u8; 12],
    pub internal: u16,
    pub external: SocketAddrV4,
}

pub fn parse_pcp_map(bytes: &[u8]) -> Result<PcpMapResponse, String> {
    let Some(bytes) = bytes.first_chunk::<60>() else {
        return Err(format!("PCP response of {} bytes", bytes.len()));
    };
    if bytes[0] != PCP_VERSION {
        return Err(format!("PCP version {}", bytes[0]));
    }
    if bytes[1] != PCP_OP_MAP | 0x80 {
        return Err(format!("PCP opcode {:#x}", bytes[1]));
    }
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&bytes[24..36]);
    let mut ip = [0u8; 16];
    ip.copy_from_slice(&bytes[44..60]);
    let external_ip = Ipv6Addr::from(ip)
        .to_ipv4_mapped()
        .unwrap_or(Ipv4Addr::UNSPECIFIED);
    Ok(PcpMapResponse {
        result: bytes[3],
        lifetime_s: u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        nonce,
        internal: u16::from_be_bytes([bytes[40], bytes[41]]),
        external: SocketAddrV4::new(external_ip, u16::from_be_bytes([bytes[42], bytes[43]])),
    })
}

pub fn pcp_result_text(code: u8) -> &'static str {
    match code {
        0 => "granted",
        1 => "unsupported version",
        2 => "not authorized",
        3 => "malformed request",
        4 => "unsupported opcode",
        5 => "unsupported option",
        6 => "malformed option",
        7 => "network failure",
        8 => "no resources",
        9 => "unsupported protocol",
        10 => "user quota exceeded",
        11 => "cannot provide the requested external port",
        12 => "client address mismatch",
        13 => "too many remote peers",
        _ => "unknown error",
    }
}

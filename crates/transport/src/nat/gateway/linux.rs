use std::net::Ipv4Addr;

use super::DefaultRoute;

pub fn default_route() -> Result<DefaultRoute, String> {
    let text = std::fs::read_to_string("/proc/net/route")
        .map_err(|err| format!("/proc/net/route: {err}"))?;
    let (gateway, iface) =
        parse_proc_route(&text).ok_or_else(|| "no IPv4 default route".to_owned())?;
    let mtu = std::fs::read_to_string(format!("/sys/class/net/{iface}/mtu"))
        .ok()
        .and_then(|text| text.trim().parse().ok());
    Ok(DefaultRoute { gateway, mtu })
}

pub fn parse_proc_route(text: &str) -> Option<(Ipv4Addr, String)> {
    const RTF_UP: u32 = 0x1;
    const RTF_GATEWAY: u32 = 0x2;
    let mut best: Option<(u32, Ipv4Addr, String)> = None;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 7 || fields[1] != "00000000" {
            continue;
        }
        let flags = u32::from_str_radix(fields[3], 16).unwrap_or(0);
        if flags & (RTF_UP | RTF_GATEWAY) != RTF_UP | RTF_GATEWAY {
            continue;
        }
        let Ok(raw) = u32::from_str_radix(fields[2], 16) else {
            continue;
        };
        let gateway = Ipv4Addr::from(raw.to_ne_bytes());
        if gateway.is_unspecified() {
            continue;
        }
        let metric = fields[6].parse::<u32>().unwrap_or(u32::MAX);
        if best
            .as_ref()
            .is_none_or(|(current, _, _)| metric < *current)
        {
            best = Some((metric, gateway, fields[0].to_owned()));
        }
    }
    best.map(|(_, gateway, iface)| (gateway, iface))
}

#[cfg(test)]
mod tests;

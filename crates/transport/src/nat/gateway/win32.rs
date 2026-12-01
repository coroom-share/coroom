use std::net::Ipv4Addr;

use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    GAA_FLAG_SKIP_UNICAST, GetAdaptersAddresses, GetIpForwardTable2, IP_ADAPTER_ADDRESSES_LH,
    MIB_IPFORWARD_TABLE2,
};
use windows::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC};

use super::DefaultRoute;

#[allow(unsafe_code)]
pub fn default_route() -> Result<DefaultRoute, String> {
    let mut table: *mut MIB_IPFORWARD_TABLE2 = std::ptr::null_mut();
    let best = unsafe {
        let status = GetIpForwardTable2(AF_INET, &mut table);
        if status.is_err() || table.is_null() {
            return Err(format!("GetIpForwardTable2: error {}", status.0));
        }
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
        let mut best: Option<(u32, Ipv4Addr, u32)> = None;
        for row in rows {
            if row.DestinationPrefix.PrefixLength != 0
                || row.Loopback
                || row.NextHop.si_family != AF_INET
            {
                continue;
            }
            let gateway = Ipv4Addr::from(row.NextHop.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes());
            if gateway.is_unspecified() {
                continue;
            }
            if best.is_none_or(|(metric, _, _)| row.Metric < metric) {
                best = Some((row.Metric, gateway, row.InterfaceIndex));
            }
        }
        FreeMibTable(table as *const _);
        best
    };
    let (_, gateway, index) = best.ok_or_else(|| "no IPv4 default route".to_owned())?;
    Ok(DefaultRoute {
        gateway,
        mtu: adapter_mtu(index),
    })
}

#[allow(unsafe_code)]
fn adapter_mtu(index: u32) -> Option<u32> {
    let flags = GAA_FLAG_SKIP_UNICAST
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    for _ in 0..3 {
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let first = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        unsafe {
            let status =
                GetAdaptersAddresses(u32::from(AF_UNSPEC.0), flags, None, Some(first), &mut size);
            if status == ERROR_BUFFER_OVERFLOW.0 {
                continue;
            }
            if status != NO_ERROR.0 {
                return None;
            }
            let mut current = first;
            while !current.is_null() {
                let adapter = &*current;
                if adapter.Anonymous1.Anonymous.IfIndex == index {
                    return Some(adapter.Mtu);
                }
                current = adapter.Next;
            }
            return None;
        }
    }
    None
}

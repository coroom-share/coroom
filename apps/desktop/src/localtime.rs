mod tzif;
pub use tzif::*;

mod posix;
pub use posix::*;

pub fn utc_offset(unix_s: i64) -> i64 {
    system::utc_offset(unix_s).unwrap_or(0)
}

pub fn clock_hhmm(unix_ms: u64) -> String {
    let unix_s = i64::try_from(unix_ms / 1000).unwrap_or(i64::MAX / 2);
    hhmm(unix_s, utc_offset(unix_s))
}

pub fn hhmm(unix_s: i64, offset: i64) -> String {
    let seconds = (unix_s + offset).rem_euclid(86_400);
    format!("{:02}:{:02}", seconds / 3600, seconds % 3600 / 60)
}

pub fn stamp(unix_s: i64, offset: i64) -> String {
    let local = unix_s + offset;
    let (days, seconds) = (local.div_euclid(86_400), local.rem_euclid(86_400));
    let year = year_of(days);
    let month = (1..=12)
        .rev()
        .find(|month| days_from_civil(year, *month, 1) <= days)
        .unwrap_or(1);
    let day = days - days_from_civil(year, month, 1) + 1;
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

#[cfg(unix)]
mod system {
    use std::path::{Path, PathBuf};

    use super::{PosixTz, tzif_offset};

    pub(super) fn utc_offset(unix_s: i64) -> Option<i64> {
        match std::env::var("TZ") {
            Ok(tz) if !tz.is_empty() => {
                let name = tz.strip_prefix(':').unwrap_or(&tz);
                let path = if name.starts_with('/') {
                    PathBuf::from(name)
                } else {
                    Path::new("/usr/share/zoneinfo").join(name)
                };
                let file = (!name.contains("..")).then(|| std::fs::read(&path).ok());
                match file.flatten() {
                    Some(bytes) => tzif_offset(&bytes, unix_s),
                    None => PosixTz::parse(name).map(|tz| tz.offset(unix_s)),
                }
            }
            _ => std::fs::read("/etc/localtime")
                .ok()
                .and_then(|bytes| tzif_offset(&bytes, unix_s)),
        }
    }
}

#[cfg(target_os = "windows")]
mod system {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    const TIME_ZONE: &str = r"SYSTEM\CurrentControlSet\Control\TimeZoneInformation";

    pub(super) fn utc_offset(_unix_s: i64) -> Option<i64> {
        let bias = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(TIME_ZONE)
            .and_then(|key| key.get_value::<u32, _>("ActiveTimeBias"))
            .ok()?;
        Some(-i64::from(bias as i32) * 60)
    }
}

#[cfg(not(any(unix, target_os = "windows")))]
mod system {
    pub(super) fn utc_offset(_unix_s: i64) -> Option<i64> {
        None
    }
}

#[cfg(test)]
mod tests;

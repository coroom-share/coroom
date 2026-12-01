use zbus::blocking::{Connection, Proxy};

pub(crate) fn promote(priority: u32) -> Result<&'static str, String> {
    if set_fifo(priority).is_ok() {
        return Ok("SCHED_FIFO");
    }
    let tid = u64::try_from(unsafe { libc::gettid() }).map_err(|err| err.to_string())?;
    if std::path::Path::new("/.flatpak-info").exists() {
        portal(tid, priority).map(|()| "portal Realtime")
    } else {
        rtkit(tid, priority).map(|()| "RealtimeKit")
    }
}

fn set_fifo(priority: u32) -> Result<(), std::io::Error> {
    let param = libc::sched_param {
        sched_priority: priority as libc::c_int,
    };
    let rc = unsafe {
        libc::sched_setscheduler(0, libc::SCHED_FIFO | libc::SCHED_RESET_ON_FORK, &param)
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

fn limit_rttime(max_us: u64) -> Result<(), String> {
    let mut current = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::getrlimit(libc::RLIMIT_RTTIME, &mut current) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let max = max_us as libc::rlim_t;
    if current.rlim_max != libc::RLIM_INFINITY && current.rlim_max <= max {
        return Ok(());
    }
    let limit = libc::rlimit {
        rlim_cur: current.rlim_cur.min(max),
        rlim_max: max,
    };
    if unsafe { libc::setrlimit(libc::RLIMIT_RTTIME, &limit) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

fn limits(proxy: &Proxy<'_>) -> Result<(u32, u64), String> {
    let max: i32 = proxy
        .get_property("MaxRealtimePriority")
        .map_err(|err| err.to_string())?;
    let rttime: i64 = proxy
        .get_property("RTTimeUSecMax")
        .map_err(|err| err.to_string())?;
    Ok((max.max(1) as u32, rttime.max(1) as u64))
}

fn rtkit(tid: u64, priority: u32) -> Result<(), String> {
    let bus = Connection::system().map_err(|err| format!("system bus: {err}"))?;
    let proxy = Proxy::new(
        &bus,
        "org.freedesktop.RealtimeKit1",
        "/org/freedesktop/RealtimeKit1",
        "org.freedesktop.RealtimeKit1",
    )
    .map_err(|err| err.to_string())?;
    let (max, rttime) = limits(&proxy).map_err(|err| format!("RealtimeKit: {err}"))?;
    limit_rttime(rttime)?;
    proxy
        .call::<_, _, ()>("MakeThreadRealtime", &(tid, priority.min(max)))
        .map_err(|err| format!("RealtimeKit: {err}"))
}

fn portal(tid: u64, priority: u32) -> Result<(), String> {
    let bus = Connection::session().map_err(|err| format!("session bus: {err}"))?;
    let proxy = Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Realtime",
    )
    .map_err(|err| err.to_string())?;
    let (max, rttime) = limits(&proxy).map_err(|err| format!("portal Realtime: {err}"))?;
    limit_rttime(rttime)?;
    let pid = u64::from(std::process::id());
    proxy
        .call::<_, _, ()>("MakeThreadRealtimeWithPID", &(pid, tid, priority.min(max)))
        .map_err(|err| format!("portal Realtime: {err}"))
}

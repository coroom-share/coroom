mod spawn;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::{Backend, Capabilities, Codec, DecoderBackend};

pub(crate) use spawn::isolated_probe;
use spawn::run_child;

pub const ENV_CHILD: &str = "COROOM_PROBE_CHILD";

const PROBE_ALL: &str = "caps";

const CAPS_LINE: &str = "caps ";

pub const ENV_IN_PROCESS: &str = "COROOM_PROBE_IN_PROCESS";

pub(super) const CHILD_TIMEOUT: Duration = Duration::from_secs(8);

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn run_if_requested() -> bool {
    ENABLED.store(true, Ordering::Release);
    let Ok(order) = std::env::var(ENV_CHILD) else {
        return false;
    };
    if order == PROBE_ALL {
        lower_priority();
        let caps = Capabilities::probe_in_process();
        println!("{CAPS_LINE}{}", crate::caps::to_wire(&caps));
        return true;
    }
    super::init_logging();
    super::set_log_level(rsmpeg::ffi::AV_LOG_QUIET);
    match run_order(&order) {
        Ok(()) => println!("ok"),
        Err(reason) => println!("error: {}", reason.replace('\n', " ")),
    }
    true
}

fn run_order(order: &str) -> Result<(), String> {
    let mut parts = order.split(':');
    let (kind, codec, backend) = (parts.next(), parts.next(), parts.next());
    let codec = codec
        .and_then(Codec::from_id)
        .ok_or_else(|| format!("invalid probe order: {order}"))?;
    let bad_backend = || format!("invalid backend in {order}");
    match kind {
        Some("enc") => {
            let backend = backend.and_then(Backend::from_id).ok_or_else(bad_backend)?;
            super::probe::open_and_encode(codec, backend)
        }
        Some("dec") => {
            let backend = backend
                .and_then(DecoderBackend::from_id)
                .ok_or_else(bad_backend)?;
            super::FfmpegDecoder::new(codec, backend)
                .map(|_| ())
                .map_err(|err| err.to_string())
        }
        _ => Err(format!("invalid probe order: {order}")),
    }
}

fn lower_priority() {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::System::Threading::{
            BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, SetPriorityClass,
        };
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    }
}

fn enabled() -> bool {
    ENABLED.load(Ordering::Acquire) && !std::env::var(ENV_IN_PROCESS).is_ok_and(|v| v == "1")
}

fn isolation_enabled() -> bool {
    enabled() && (std::env::var(ENV_CHILD).is_err() || in_probe_all())
}

fn in_probe_all() -> bool {
    std::env::var(ENV_CHILD).is_ok_and(|order| order == PROBE_ALL)
}

pub(crate) fn isolated_encoder_open(codec: Codec, backend: Backend) -> Result<(), String> {
    if !isolation_enabled() {
        return Ok(());
    }
    run_child(&format!("enc:{}:{}", codec.id(), backend.id()))
}

pub(crate) fn isolated_decoder_open(codec: Codec, backend: DecoderBackend) -> Result<(), String> {
    if !isolation_enabled() {
        return Ok(());
    }
    run_child(&format!("dec:{}:{}", codec.id(), backend.id()))
}

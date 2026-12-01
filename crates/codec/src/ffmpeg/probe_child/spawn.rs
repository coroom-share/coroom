use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use super::{CAPS_LINE, CHILD_TIMEOUT, ENV_CHILD, PROBE_ALL, enabled};
use crate::Capabilities;

pub(crate) fn isolated_probe() -> Option<Result<Capabilities, String>> {
    if !enabled() || std::env::var(ENV_CHILD).is_ok() {
        return None;
    }
    let (mut child, lines) = spawn(PROBE_ALL).ok()?;
    let limit = crate::ffmpeg::probe::worst_case() + CHILD_TIMEOUT;
    let deadline = Instant::now() + limit;
    let result = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match lines.recv_timeout(left) {
            Ok(Some(line)) => {
                if let Some(json) = line.strip_prefix(CAPS_LINE) {
                    break crate::caps::from_wire(json).ok_or_else(|| {
                        "the codec probe in a separate process gave an unreadable result".to_owned()
                    });
                }
            }
            Ok(None) => {
                let status = child.wait().map(|status| describe_status(&status));
                break Err(format!(
                    "the codec probe in a separate process ended without a result ({})",
                    status.unwrap_or_else(|err| err.to_string())
                ));
            }
            Err(_) => {
                break Err(format!(
                    "the codec probe in a separate process did not finish within {} s",
                    limit.as_secs()
                ));
            }
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    Some(result)
}

type Verdicts = Mutex<HashMap<String, Result<(), String>>>;

fn verdicts() -> &'static Verdicts {
    static VERDICTS: OnceLock<Verdicts> = OnceLock::new();
    VERDICTS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn run_child(order: &str) -> Result<(), String> {
    if let Some(verdict) = verdicts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(order)
    {
        return verdict.clone();
    }
    let verdict = spawn_child(order);
    verdicts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(order.to_owned(), verdict.clone());
    verdict
}

fn spawn_child(order: &str) -> Result<(), String> {
    let (mut child, lines) = spawn(order)?;
    let deadline = Instant::now() + CHILD_TIMEOUT;
    let mut verdict = String::new();
    loop {
        match lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(Some(line)) => verdict = line,
            Ok(None) => break,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "the probe in a separate process did not answer within {} s",
                    CHILD_TIMEOUT.as_secs()
                ));
            }
        }
    }
    let status = child
        .wait()
        .map_err(|err| format!("the probe process did not exit cleanly: {err}"))?;
    let verdict = verdict.trim();
    if status.success() && verdict == "ok" {
        return Ok(());
    }
    if let Some(reason) = verdict.strip_prefix("error: ") {
        return Err(reason.to_owned());
    }
    Err(format!(
        "the probe died abruptly ({}); this is usually a Vulkan loader (libvulkan1) too old for \
         the driver or for FFmpeg: update it or use another backend",
        describe_status(&status)
    ))
}

fn spawn(order: &str) -> Result<(Child, Receiver<Option<String>>), String> {
    let exe = std::env::current_exe()
        .map_err(|err| format!("cannot tell which executable to relaunch for the probe: {err}"))?;
    let mut command = Command::new(exe);
    command
        .env(ENV_CHILD, order)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    }
    let mut child = command
        .spawn()
        .map_err(|err| format!("could not launch the probe process: {err}"))?;
    let stdout = child.stdout.take();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        if let Some(stdout) = stdout {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(Some(line)).is_err() {
                    return;
                }
            }
        }
        let _ = tx.send(None);
    });
    Ok((child, rx))
}

fn describe_status(status: &ExitStatus) -> String {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            let name = match signal {
                libc::SIGSEGV => "SIGSEGV",
                libc::SIGABRT => "SIGABRT",
                libc::SIGBUS => "SIGBUS",
                libc::SIGILL => "SIGILL",
                libc::SIGFPE => "SIGFPE",
                _ => "signal",
            };
            return format!("{name} {signal}");
        }
    }
    match status.code() {
        Some(code) => format!("code {code}"),
        None => "no code".to_owned(),
    }
}

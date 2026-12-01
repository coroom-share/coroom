use wasapi::AudioClient;

use super::devices::{app_key_for_pid, display_name};
use super::endpoint::{Endpoint, backend};
use super::running::Running;
use crate::platform::ring::Shared;
use crate::{AudioError, AudioFormat};

pub(crate) struct AppSessions;

impl AppSessions {
    #[allow(unsafe_code)]
    fn sessions() -> Result<Vec<(String, String, String)>, AudioError> {
        use windows::Win32::Media::Audio::{
            AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2,
            IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
        };
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
        use windows::core::{HRESULT, Interface};

        let _ = wasapi::initialize_mta();
        let own = std::process::id();
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(backend)?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(backend)?;
            let manager: IAudioSessionManager2 =
                device.Activate(CLSCTX_ALL, None).map_err(backend)?;
            let sessions = manager.GetSessionEnumerator().map_err(backend)?;
            let count = sessions.GetCount().map_err(backend)?;
            let mut out = Vec::new();
            for index in 0..count {
                let Ok(control) = sessions.GetSession(index) else {
                    continue;
                };
                let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if control.IsSystemSoundsSession() == HRESULT(0) {
                    continue;
                }
                let Ok(pid) = control.GetProcessId() else {
                    continue;
                };
                if pid == 0 || pid == own {
                    continue;
                }
                match control.GetState() {
                    Ok(state) if state != AudioSessionStateExpired => {}
                    _ => continue,
                }
                let Some(key) = app_key_for_pid(pid) else {
                    continue;
                };
                let session_name = match control.GetDisplayName() {
                    Ok(name) if !name.is_null() => {
                        let text = name.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(name.0 as *const _));
                        text
                    }
                    _ => String::new(),
                };
                let name = display_name(&session_name, &key);
                out.push((key, name, pid.to_string()));
            }
            Ok(out)
        }
    }
}

impl crate::apps::AppBackend for AppSessions {
    fn playing(&self) -> Result<Vec<crate::apps::PlayingApp>, AudioError> {
        static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let supported = *SUPPORTED.get_or_init(|| {
            let _ = wasapi::initialize_mta();
            AudioClient::new_application_loopback_client(std::process::id(), false).is_ok()
        });
        if !supported {
            return Err(AudioError::Unsupported(
                "per-application audio needs Windows 10 20348 or later".to_owned(),
            ));
        }
        Ok(crate::platform::group::group(Self::sessions()?))
    }

    fn open(&self, stream: &str, format: AudioFormat) -> Result<crate::apps::Tap, AudioError> {
        let pid: u32 = stream
            .parse()
            .map_err(|_| backend(format!("invalid application stream: \"{stream}\"")))?;
        let shared = Shared::new(format);
        let running = Running::start(Endpoint::ProcessTree(pid), format, &shared, None)?;
        Ok(crate::apps::Tap {
            shared,
            _guard: Box::new(running),
        })
    }

    fn label(&self) -> &'static str {
        "WASAPI"
    }

    fn covering(&self, streams: Vec<String>) -> Vec<String> {
        let parents = parent_pids();
        let wanted: std::collections::HashSet<u32> =
            streams.iter().filter_map(|s| s.parse().ok()).collect();
        streams
            .into_iter()
            .filter(|stream| {
                stream
                    .parse::<u32>()
                    .map_or(true, |pid| !has_ancestor_in(pid, &parents, &wanted))
            })
            .collect()
    }
}

#[allow(unsafe_code)]
fn parent_pids() -> std::collections::HashMap<u32, u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let mut out = std::collections::HashMap::new();
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return out;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    unsafe {
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            out.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    out
}

pub(super) fn has_ancestor_in(
    pid: u32,
    parents: &std::collections::HashMap<u32, u32>,
    set: &std::collections::HashSet<u32>,
) -> bool {
    let mut current = pid;
    for _ in 0..32 {
        match parents.get(&current) {
            Some(&parent) if parent != 0 && parent != current => {
                if set.contains(&parent) {
                    return true;
                }
                current = parent;
            }
            _ => return false,
        }
    }
    false
}

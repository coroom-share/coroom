use std::sync::mpsc;
use std::thread::JoinHandle;

#[derive(Debug)]
pub struct IdleInhibitor {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl IdleInhibitor {
    pub fn start(reason: &str) -> Self {
        let (stop, stopped) = mpsc::channel();
        let reason = reason.to_owned();
        let thread = std::thread::Builder::new()
            .name("coroom-inhibit".into())
            .spawn(move || hold(&reason, stopped))
            .map_err(|err| tracing::warn!(error = %err, "no thread to inhibit the screen lock"))
            .ok();
        Self {
            stop: Some(stop),
            thread,
        }
    }
}

impl Drop for IdleInhibitor {
    fn drop(&mut self) {
        self.stop.take();
        self.thread.take();
    }
}

#[cfg(target_os = "linux")]
const PORTAL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(target_os = "linux")]
fn hold(reason: &str, stopped: mpsc::Receiver<()>) {
    use ashpd::desktop::inhibit::{InhibitFlags, InhibitOptions, InhibitProxy};

    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            tracing::warn!(error = %err, "no runtime for the Inhibit portal");
            return;
        }
    };
    runtime.block_on(async {
        let inhibit = async {
            let proxy = InhibitProxy::new().await?;
            let request = proxy
                .inhibit(
                    None,
                    InhibitFlags::Idle.into(),
                    InhibitOptions::default().set_reason(reason),
                )
                .await?;
            Ok::<_, ashpd::Error>((proxy, request))
        };
        let (proxy, request) = match tokio::time::timeout(PORTAL_TIMEOUT, inhibit).await {
            Ok(Ok(held)) => held,
            Ok(Err(err)) => {
                tracing::warn!(error = %err, "the Inhibit portal does not inhibit the screen lock");
                return;
            }
            Err(_) => {
                tracing::warn!("the Inhibit portal did not answer; the screen may lock");
                return;
            }
        };
        tracing::info!("screen lock inhibited while the stream lasts");
        let _ = tokio::task::spawn_blocking(move || stopped.recv()).await;
        match tokio::time::timeout(PORTAL_TIMEOUT, request.close()).await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => tracing::debug!(error = %err, "closing the inhibition"),
            Err(_) => tracing::debug!("the portal did not answer when closing the inhibition"),
        }
        drop(proxy);
        tracing::info!("the screen may lock again");
    });
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn hold(reason: &str, stopped: mpsc::Receiver<()>) {
    use windows::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };

    let _ = reason;
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
    tracing::info!("screen lock inhibited while the stream lasts");
    let _ = stopped.recv();
    unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn hold(reason: &str, stopped: mpsc::Receiver<()>) {
    let _ = reason;
    let _ = stopped.recv();
}

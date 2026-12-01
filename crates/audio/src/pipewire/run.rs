use std::sync::Arc;
use std::thread;

use pipewire as pw;
use pw::spa;
use pw::spa::param::audio::{AudioFormat as SpaAudioFormat, AudioInfoRaw};
use pw::spa::pod::Pod;

use super::process::process;
use super::stream::{Kind, Running, StreamData, backend, format_param, no_daemon, valid_name};
use super::{CAPTURE_LATENCY, CONNECT_TIMEOUT, PLAYBACK_LATENCY};
use crate::platform::ring::{Pull, Shared};
use crate::{AudioError, AudioFormat, Render, SAMPLE_RATE_HZ};

fn run_stream(
    kind: Kind,
    format: AudioFormat,
    target: Option<String>,
    shared: Arc<Shared>,
    pull: Option<Render>,
    quit: pw::channel::Receiver<()>,
    ready: std::sync::mpsc::Sender<Result<(), AudioError>>,
) {
    let setup = || -> Result<(), AudioError> {
        pw::init();
        let main_loop = pw::main_loop::MainLoopRc::new(None).map_err(no_daemon)?;
        let context = pw::context::ContextRc::new(&main_loop, None).map_err(no_daemon)?;
        let core = context.connect_rc(None).map_err(no_daemon)?;
        let (category, role, name, latency) = match &kind {
            Kind::Capture { role, .. } => ("Capture", *role, "coroom-capture", CAPTURE_LATENCY),
            Kind::Playback => ("Playback", "Game", "coroom-playback", PLAYBACK_LATENCY),
        };
        let mut props = pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => category,
            *pw::keys::MEDIA_ROLE => role,
            *pw::keys::NODE_LATENCY => latency,
            *pw::keys::APP_NAME => "coroom",
            *pw::keys::NODE_NAME => name,
        };
        if let Kind::Capture {
            capture_sink: true, ..
        } = kind
        {
            props.insert(*pw::keys::STREAM_CAPTURE_SINK, "true");
        }
        if let Some(target) = &target {
            props.insert("target.object", valid_name(target)?);
        }
        if let Kind::Capture { role: "Game", .. } = kind {
            props.insert("state.restore-props", "false");
        }
        let stream = pw::stream::StreamBox::new(&core, name, props).map_err(backend)?;
        let data = StreamData {
            shared: Arc::clone(&shared),
            kind: kind.clone(),
            format,
            channels: usize::from(format.channels),
            info: AudioInfoRaw::default(),
            scratch: [0; crate::MAX_FRAME_SAMPLES],
            pull: pull.map(Pull::new),
        };
        let errors = Arc::clone(&shared);
        let _listener = stream
            .add_local_listener_with_user_data(data)
            .state_changed(move |_, _, _, new| match new {
                pw::stream::StreamState::Error(message) => {
                    errors.fail(backend(message));
                }
                pw::stream::StreamState::Unconnected => errors.fail(AudioError::DeviceLost),
                _ => {}
            })
            .param_changed(|_, data, id, param| {
                let Some(param) = param else {
                    return;
                };
                if id != spa::param::ParamType::Format.as_raw() {
                    return;
                }
                if data.info.parse(param).is_err() {
                    data.shared.fail(backend("unreadable audio format"));
                    return;
                }
                let channels = data.info.channels() as usize;
                if data.info.format() != SpaAudioFormat::S16LE
                    || data.info.rate() != SAMPLE_RATE_HZ
                    || channels != data.channels
                {
                    data.shared.fail(AudioError::Unsupported(format!(
                        "PipeWire negotiated {:?} at {} Hz with {channels} channels (S16LE at 48 kHz with \
                         {} was requested)",
                        data.info.format(),
                        data.info.rate(),
                        data.channels
                    )));
                }
            })
            .process(process)
            .register()
            .map_err(backend)?;
        let param = format_param(format)?;
        let pod = Pod::from_bytes(&param).ok_or_else(|| backend("invalid format"))?;
        let direction = match kind {
            Kind::Capture { .. } => spa::utils::Direction::Input,
            Kind::Playback => spa::utils::Direction::Output,
        };
        stream
            .connect(
                direction,
                None,
                pw::stream::StreamFlags::AUTOCONNECT
                    | pw::stream::StreamFlags::MAP_BUFFERS
                    | pw::stream::StreamFlags::RT_PROCESS,
                &mut [pod],
            )
            .map_err(backend)?;
        let quit_loop = main_loop.clone();
        let _quit = quit.attach(main_loop.loop_(), move |()| quit_loop.quit());
        let _ = ready.send(Ok(()));
        main_loop.run();
        let _ = stream.disconnect();
        Ok(())
    };
    if let Err(err) = setup() {
        shared.fail(err.clone());
        let _ = ready.send(Err(err));
    }
}

pub(super) fn spawn(
    kind: Kind,
    format: AudioFormat,
    target: Option<String>,
    shared: &Arc<Shared>,
    pull: Option<Render>,
) -> Result<Running, AudioError> {
    let (quit_tx, quit_rx) = pw::channel::channel::<()>();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let thread_shared = Arc::clone(shared);
    let thread = thread::Builder::new()
        .name("pipewire-audio".into())
        .spawn(move || {
            run_stream(kind, format, target, thread_shared, pull, quit_rx, ready_tx);
        })
        .map_err(|err| backend(format!("could not create the thread: {err}")))?;
    let mut running = Running {
        quit: quit_tx,
        thread: Some(thread),
    };
    match ready_rx.recv_timeout(CONNECT_TIMEOUT) {
        Ok(Ok(())) => Ok(running),
        Ok(Err(err)) => {
            running.stop();
            Err(err)
        }
        Err(_) => {
            running.stop();
            Err(no_daemon("the server did not answer in time"))
        }
    }
}

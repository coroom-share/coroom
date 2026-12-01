use std::os::fd::OwnedFd;
use std::sync::{Arc, PoisonError};

use pipewire as pw;
use pw::spa;
use pw::spa::pod::Pod;

use super::backend;
use super::buffer::{BufferPtr, LiveBuffers};
use super::diag::StreamDiag;
use super::negotiate::format_changed;
use super::params::format_params;
use super::process::process;
use super::state::{StreamState, add_buffer, remove_buffer, state_changed};
use crate::mailbox::Mailbox;
use crate::{CaptureError, CaptureOptions, GpuFrames};

pub(super) type Signals = (pw::channel::Receiver<()>, pw::channel::Receiver<()>);

pub(super) fn pods(params: &[Vec<u8>]) -> Result<Vec<&Pod>, CaptureError> {
    params
        .iter()
        .map(|bytes| Pod::from_bytes(bytes).ok_or_else(|| backend("invalid PipeWire parameter")))
        .collect()
}

fn setup(
    fd: OwnedFd,
    node_id: u32,
    (gpu, options): (GpuFrames, CaptureOptions),
    mailbox: &Arc<Mailbox>,
    diag: Arc<StreamDiag>,
    (quit, renegotiate): Signals,
    ready: &std::sync::mpsc::Sender<Result<(), CaptureError>>,
) -> Result<(), CaptureError> {
    pw::init();
    let main_loop = pw::main_loop::MainLoopRc::new(None).map_err(backend)?;
    let context = pw::context::ContextRc::new(&main_loop, None).map_err(backend)?;
    let core = context.connect_fd_rc(fd, None).map_err(backend)?;
    let stream = pw::stream::StreamBox::new(
        &core,
        "coroom",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .map_err(backend)?;

    let (release_tx, release_rx) = pw::channel::channel::<BufferPtr>();
    let live: LiveBuffers = Arc::default();
    let state = StreamState::new(
        (&gpu, options),
        Arc::clone(mailbox),
        diag,
        release_tx,
        Arc::clone(&live),
    );
    let _listener = stream
        .add_local_listener_with_user_data(state)
        .state_changed(state_changed)
        .param_changed(format_changed)
        .add_buffer(add_buffer)
        .remove_buffer(remove_buffer)
        .process(process)
        .register()
        .map_err(backend)?;

    let modifiers = match &gpu {
        GpuFrames::DmaBuf { modifiers } => Some(modifiers.as_slice()),
        _ => None,
    };
    let formats = format_params(modifiers, options)?;
    stream
        .connect(
            spa::utils::Direction::Input,
            Some(node_id),
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS
                | pw::stream::StreamFlags::RT_PROCESS,
            &mut pods(&formats)?,
        )
        .map_err(backend)?;

    let quit_loop = main_loop.clone();
    let _quit = quit.attach(main_loop.loop_(), move |()| quit_loop.quit());
    let raw_stream = stream.as_raw_ptr();
    let _release = release_rx.attach(main_loop.loop_(), move |buffer: BufferPtr| {
        let live = live.lock().unwrap_or_else(PoisonError::into_inner);
        if live.get(&(buffer.raw as usize)) != Some(&buffer.id) {
            tracing::debug!("PipeWire: buffer returned after removal; dropped");
            return;
        }
        unsafe { pw::sys::pw_stream_queue_buffer(raw_stream, buffer.raw) };
    });
    let shm_params = format_params(None, options)?;
    let renegotiate_mailbox = Arc::clone(mailbox);
    let _renegotiate = renegotiate.attach(main_loop.loop_(), move |()| {
        tracing::info!(
            "PipeWire: the encoder does not import DMA-BUF; renegotiating to shared memory"
        );
        if let Err(err) = update_params_raw(raw_stream, &shm_params) {
            renegotiate_mailbox.fail(err);
        }
    });
    let registry = core.get_registry_rc().map_err(backend)?;
    let lost_mailbox = Arc::clone(mailbox);
    let _registry = registry
        .add_listener_local()
        .global_remove(move |id| {
            if id == node_id {
                tracing::info!(node_id, "PipeWire: the shared node no longer exists");
                lost_mailbox.fail(CaptureError::TargetLost);
            }
        })
        .register();
    let _ = ready.send(Ok(()));
    main_loop.run();
    let _ = stream.disconnect();
    Ok(())
}

pub(super) fn run_stream(
    (fd, node_id): (OwnedFd, u32),
    setup_options: (GpuFrames, CaptureOptions),
    mailbox: Arc<Mailbox>,
    diag: Arc<StreamDiag>,
    signals: Signals,
    ready: std::sync::mpsc::Sender<Result<(), CaptureError>>,
) {
    if let Err(err) = setup(fd, node_id, setup_options, &mailbox, diag, signals, &ready) {
        mailbox.fail(err.clone());
        let _ = ready.send(Err(err));
    }
}

fn update_params_raw(
    stream: *mut pw::sys::pw_stream,
    params: &[Vec<u8>],
) -> Result<(), CaptureError> {
    let mut pods: Vec<*const spa::sys::spa_pod> = pods(params)?
        .into_iter()
        .map(|pod| pod.as_raw_ptr().cast_const())
        .collect();
    let result =
        unsafe { pw::sys::pw_stream_update_params(stream, pods.as_mut_ptr(), pods.len() as u32) };
    if result < 0 {
        return Err(backend(format!("pw_stream_update_params: {result}")));
    }
    Ok(())
}

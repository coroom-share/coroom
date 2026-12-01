use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;

use coroom_codec::EncoderSet;
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::control::{Hello, Role as WireRole};
use coroom_transport::rate::Congestion;
use coroom_transport::{Endpoint, EndpointOptions};
use tokio::sync::mpsc;

use super::ctx::HostCtx;
use super::cursor::cursor_loop;
use super::gate::KeyframeGate;
use super::links::Links;
use super::main_loop::main_loop;
use super::network;
use super::probe::watch_relay;
use super::rate::rate_loop;
use super::room::Room;
use super::setup::{bind_relay, create_group, create_room};
use super::sound::AudioInfo;
use crate::loopback::{EncodeControl, LoopbackConfig};
use crate::remote::input::HostInput;
use crate::remote::{Command, Core, RemoteConfig, SessionEvent, advertised_candidates, lock};
use crate::{SessionError, SessionState};

#[allow(clippy::too_many_arguments)]
pub(super) async fn host_main(
    core: Arc<Core>,
    config: RemoteConfig,
    video: LoopbackConfig,
    encoders: EncoderSet,
    links: Arc<std::sync::Mutex<Links>>,
    encode: Arc<EncodeControl>,
    gate: Arc<KeyframeGate>,
    input: Arc<HostInput>,
    audio_info: AudioInfo,
    commands: mpsc::UnboundedReceiver<Command>,
) {
    let result = run_host(
        Arc::clone(&core),
        config,
        video,
        encoders,
        links,
        encode,
        gate,
        input,
        audio_info,
        commands,
    )
    .await;
    core.end(result.err());
}

#[allow(clippy::too_many_arguments)]
async fn run_host(
    core: Arc<Core>,
    config: RemoteConfig,
    video: LoopbackConfig,
    encoders: EncoderSet,
    links: Arc<std::sync::Mutex<Links>>,
    encode: Arc<EncodeControl>,
    gate: Arc<KeyframeGate>,
    input: Arc<HostInput>,
    audio_info: AudioInfo,
    mut commands: mpsc::UnboundedReceiver<Command>,
) -> Result<(), SessionError> {
    let identity = Arc::clone(&core.identity);
    let options = EndpointOptions {
        congestion: Congestion::Media,
        initial_target_kbps: crate::remote::start_kbps(video.bitrate_kbps),
    };
    let endpoint = Endpoint::bind(&identity, config.bind, options)
        .map_err(network("could not open the UDP socket"))?;
    let mapping_task = crate::remote::start_port_mapping(&config, &endpoint);
    let mut mapping_rx = crate::remote::watch_port_mapping(&core, mapping_task);
    let (mut signal, code, relay) = create_room(&core, &config, &endpoint).await?;
    let binding = bind_relay(&core, &endpoint, &relay).await;
    let relay = relay.filter(|_| binding.is_some());
    if config.force_relay && relay.is_none() {
        return Err(SessionError::Rejected(
            "the relay was requested (--force-relay) but the room does not have it".to_owned(),
        ));
    }
    let group = create_group(&core)?;
    let observed = signal.observed();
    let candidates = if config.force_relay {
        mapping_rx = None;
        Vec::new()
    } else {
        advertised_candidates(&config, &endpoint, observed, None)
    };
    *lock(&core.room_code) = Some(code.clone());

    let ctx = Arc::new(HostCtx {
        core: Arc::clone(&core),
        relay_info: std::sync::Mutex::new(relay),
        relay_binding: std::sync::Mutex::new(binding),
        config,
        video: std::sync::Mutex::new(video),
        endpoint,
        signal: signal.sender(),
        links,
        encode,
        gate,
        pending: std::sync::Mutex::new(None),
        hello: Hello {
            protocol_version: PROTOCOL_VERSION,
            identity_pk: identity.public_key(),
            role: WireRole::Host,
        },
        max_kbps: AtomicU32::new(video.bitrate_kbps),
        format_note: std::sync::Mutex::new(None),
        encoders: std::sync::Mutex::new(encoders),
        guest_caps: std::sync::Mutex::new(BTreeMap::new()),
        current: tokio::sync::Mutex::new(None),
        input,
        audio_info,
        announced_sharing: std::sync::Mutex::new(true),
        moving: std::sync::Mutex::new(None),
        encoder_trouble: std::sync::Mutex::new(Default::default()),
    });
    ctx.encode.set_size_listener(Box::new({
        let ctx = Arc::downgrade(&ctx);
        move |size| {
            if let Some(ctx) = ctx.upgrade() {
                ctx.announce_frame_size(size);
            }
        }
    }));
    let mut room = Room {
        ctx: Arc::clone(&ctx),
        group,
        code: code.clone(),
        candidates,
        members: BTreeMap::new(),
        connecting: BTreeMap::new(),
        moved: None,
    };
    core.emit(SessionEvent::RoomCreated {
        code,
        fingerprint: identity.fingerprint(),
    });
    core.set_state(SessionState::Active);
    tokio::spawn(rate_loop(Arc::clone(&ctx)));
    tokio::spawn(cursor_loop(Arc::clone(&ctx)));
    if let Some(binding) = lock(&ctx.relay_binding).as_ref() {
        tokio::spawn(watch_relay(Arc::downgrade(&ctx), binding.watch()));
    }
    let result = main_loop(&mut room, &mut signal, &mut commands, mapping_rx, observed).await;
    room.shutdown().await;
    signal.close();
    result
}

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use coroom_transport::bulk::BulkPacer;
use coroom_transport::connect::{Connector, Established, ExtraCandidates};
use coroom_transport::media::{MediaReceiver, MediaReceiverConfig};
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::control::{ControlMessage, Hello, Role as WireRole};
use coroom_transport::quic::{ControlReceiver, ControlSender};
use coroom_transport::{Endpoint, Path};

use super::super::super::chat::image::image_upload_ceiling_kbps;
use super::super::super::{Core, GUEST_FRAME_INTERVAL, REPLY_TIMEOUT, lock};
use super::super::network;
use super::Dial;
use crate::SessionError;

type HostLink = (
    Established,
    ControlSender,
    ControlReceiver,
    Arc<MediaReceiver>,
);

pub(super) async fn establish(
    core: &Core,
    endpoint: Endpoint,
    dial: Dial,
    extra: ExtraCandidates,
) -> Result<HostLink, SessionError> {
    let identity_pk = endpoint.public_key();
    let established = Connector::new(endpoint)
        .with_timeout(dial.punch_timeout)
        .force_relay(dial.force_relay)
        .connect_with(dial.host_pk, &dial.candidates, dial.relay, Some(extra))
        .await
        .map_err(network("could not connect to the host"))?;
    let connection = &established.connection;
    let control = tokio::time::timeout(
        REPLY_TIMEOUT,
        connection.open_control(Hello {
            protocol_version: PROTOCOL_VERSION,
            identity_pk,
            role: WireRole::Guest,
        }),
    )
    .await
    .map_err(|_| SessionError::Network("the host did not answer the control stream".into()))?
    .map_err(network("control"))?;
    let (reply, control_rx, hello) = control.split();
    if hello.role != WireRole::Host || hello.identity_pk != dial.host_pk {
        connection.close("identity");
        return Err(SessionError::Crypto(
            "the control stream is not from the room's host".to_owned(),
        ));
    }
    let receiver = Arc::new(MediaReceiver::new(
        connection.clone(),
        reply.clone(),
        MediaReceiverConfig {
            frame_interval: GUEST_FRAME_INTERVAL,
        },
    ));
    {
        let mut link = lock(&core.link);
        link.path = Some(established.path);
        link.connection = Some(connection.clone());
        link.receiver = Some(Arc::clone(&receiver));
        link.control = Some(reply.clone());
        let relay = (established.path == Path::Relayed).then_some(link.relay_max_kbps);
        let mut pacer = BulkPacer::new(Instant::now());
        pacer.set_ceiling_kbps(image_upload_ceiling_kbps(0, relay));
        link.bulk = Some(Arc::new(Mutex::new(pacer)));
        if core.video_paused.load(Ordering::Acquire) {
            let _ = reply.send(&ControlMessage::VideoPaused { paused: true });
        }
    }
    Ok((established, reply, control_rx, receiver))
}

use std::sync::Arc;

use quinn::crypto::rustls::QuicServerConfig;

use super::{
    DATAGRAM_BUFFER, DEFAULT_MTU_UPPER_BOUND, EndpointOptions, IDLE_TIMEOUT, INITIAL_MTU,
    KEEP_ALIVE, MAX_ACK_DELAY, MIN_SEND_BUFFER, MTU_HEADERS, SEND_QUEUE_TIME,
};
use crate::rate::{Congestion, CongestionShared};

pub fn mtu_upper_bound(adapter_mtu: u32) -> u16 {
    let payload = adapter_mtu.saturating_sub(MTU_HEADERS);
    u16::try_from(payload)
        .unwrap_or(DEFAULT_MTU_UPPER_BOUND)
        .clamp(INITIAL_MTU, DEFAULT_MTU_UPPER_BOUND)
}

pub(super) fn local_mtu_upper_bound() -> Option<u16> {
    let route = match crate::nat::default_route() {
        Ok(route) => route,
        Err(err) => {
            tracing::debug!(error = %err, "no default route: MTU probing uses the quinn ceiling");
            return None;
        }
    };
    let mtu = route.mtu?;
    let bound = mtu_upper_bound(mtu);
    tracing::info!(
        adapter_mtu = mtu,
        upper_bound = bound,
        "MTU probe ceiling from the default route adapter"
    );
    Some(bound)
}

pub fn datagram_send_buffer(max_kbps: u32) -> usize {
    let bytes = (u64::from(max_kbps) * 1000 / 8) as f64 * SEND_QUEUE_TIME.as_secs_f64();
    (bytes as usize).clamp(MIN_SEND_BUFFER, DATAGRAM_BUFFER)
}

pub fn transport_config(
    shared: &Arc<CongestionShared>,
    congestion: Congestion,
) -> quinn::TransportConfig {
    let mut config = quinn::TransportConfig::default();
    config
        .keep_alive_interval(Some(KEEP_ALIVE))
        .initial_mtu(INITIAL_MTU)
        .min_mtu(INITIAL_MTU)
        .datagram_receive_buffer_size(Some(DATAGRAM_BUFFER))
        .datagram_send_buffer_size(DATAGRAM_BUFFER)
        .congestion_controller_factory(congestion.factory(shared));
    let mut ack_frequency = quinn::AckFrequencyConfig::default();
    ack_frequency.max_ack_delay(Some(MAX_ACK_DELAY));
    config.ack_frequency_config(Some(ack_frequency));
    if let Ok(idle) = quinn::IdleTimeout::try_from(IDLE_TIMEOUT) {
        config.max_idle_timeout(Some(idle));
    }
    config
}

pub(super) fn endpoint_transport_config(
    shared: &Arc<CongestionShared>,
    congestion: Congestion,
    max_kbps: u32,
    mtu_upper_bound: Option<u16>,
) -> quinn::TransportConfig {
    let mut config = transport_config(shared, congestion);
    config.datagram_send_buffer_size(datagram_send_buffer(max_kbps));
    if let Some(bound) = mtu_upper_bound {
        let mut discovery = quinn::MtuDiscoveryConfig::default();
        discovery.upper_bound(bound);
        config.mtu_discovery_config(Some(discovery));
    }
    config
}

pub fn endpoint_config() -> quinn::EndpointConfig {
    let mut config = quinn::EndpointConfig::default();
    config.grease_quic_bit(false);
    config
}

pub(super) fn path_mtu_upper_bound(adapter: Option<u16>, relayed: bool) -> Option<u16> {
    if !relayed {
        return adapter;
    }
    let bound = adapter.unwrap_or(DEFAULT_MTU_UPPER_BOUND);
    Some(
        bound
            .saturating_sub(coroom_proto::relay::DATA_HEADER as u16)
            .max(INITIAL_MTU),
    )
}

pub(super) fn server_config(
    crypto: &Arc<QuicServerConfig>,
    options: EndpointOptions,
    mtu_upper_bound: Option<u16>,
    relayed: bool,
) -> (quinn::ServerConfig, Arc<CongestionShared>) {
    let shared = CongestionShared::new(options.initial_target_kbps);
    let mut config = quinn::ServerConfig::with_crypto(Arc::clone(crypto) as _);
    config.transport_config(Arc::new(endpoint_transport_config(
        &shared,
        options.congestion,
        options.max_kbps(),
        path_mtu_upper_bound(mtu_upper_bound, relayed),
    )));
    config.migration(true);
    (config, shared)
}

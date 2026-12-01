use std::collections::HashMap;

use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::api::{AdminUsage, RoomInfo, Rooms, Settings, UserUsage};

use crate::ServerState;
use crate::api::{Handled, as_u64, bad_request, db_error, ok};
use crate::clock;
use crate::routes::{Request, SERVER_VERSION};

pub(super) async fn usage(state: &ServerState, request: &Request) -> Handled {
    let day = match request.query_param("month") {
        Some(month) => clock::parse_month(month)
            .ok_or_else(|| bad_request("the month must be formatted as YYYY-MM"))?,
        None => clock::day_of(clock::now()),
    };
    let (first, last) = clock::month_range(day);
    let mut totals: HashMap<i64, (String, u64)> = state
        .db
        .usage_by_user(first, last)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(|(id, name, bytes)| (id, (name, bytes)))
        .collect();
    for (user, bytes) in state.quota.pending_between(first, last) {
        match totals.get_mut(&user) {
            Some((_, total)) => *total += bytes,
            None => {
                let name = state
                    .db
                    .user_by_id(user)
                    .await
                    .map_err(db_error)?
                    .map(|user| user.username)
                    .unwrap_or_default();
                totals.insert(user, (name, bytes));
            }
        }
    }
    let mut users: Vec<UserUsage> = totals
        .into_iter()
        .map(|(user_id, (username, bytes))| UserUsage {
            user_id: as_u64(user_id),
            username,
            bytes,
        })
        .collect();
    users.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.username.cmp(&b.username)));
    ok(&AdminUsage {
        month: clock::month_label(day),
        quota_bytes: state.quota.quota_bytes(),
        total: users.iter().map(|user| user.bytes).sum(),
        users,
    })
}

pub(super) fn rooms(state: &ServerState) -> Handled {
    let counters = state.relay.counters();
    let rooms = state
        .hub
        .room_summaries()
        .into_iter()
        .map(|room| {
            let counters = counters.get(&room.id).copied().unwrap_or_default();
            RoomInfo {
                guests: room.guests as u64,
                relayed: room.relay,
                relay_bytes: counters.bytes,
                relay_dropped: counters.dropped,
            }
        })
        .collect();
    ok(&Rooms { rooms })
}

pub(super) fn settings(state: &ServerState) -> Handled {
    let config = &state.config;
    let (udp_reachable, udp_checked_at) = state.udp.get();
    ok(&Settings {
        version: SERVER_VERSION.to_owned(),
        protocol: PROTOCOL_VERSION,
        source_url: config.source_url.clone(),
        public_host: config.public_host.clone(),
        public_udp_port: state.public_udp_port(),
        public_tcp_port: state.public_tcp_port(),
        tls_mode: config.tls_mode.to_string(),
        certificate_fingerprint: state.certs.fingerprint(),
        certificate_not_after: state
            .certs
            .validity()
            .map(|(_, not_after)| clock::rfc3339(not_after)),
        registration: config.registration.to_string(),
        relay_enabled: config.relay_enabled,
        relay_quota_gb_per_month: config.relay_quota_gb_per_month,
        relay_max_kbps: config.relay_max_kbps,
        max_guests_per_room: config.max_guests_per_room,
        udp_reachable,
        udp_checked_at: udp_checked_at.map(clock::rfc3339),
        dev_mode: config.dev_token.is_some(),
    })
}

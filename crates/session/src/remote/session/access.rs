use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use coroom_transport::crypto::{ChatKey, MediaKeyRing};
use crossbeam_channel as channel;

use super::RemoteSession;
use crate::SessionError;
use crate::latency::{LatencyLedger, LatencySummary, LinkSummary};
use crate::preview::PreviewTap;
use crate::remote::{AudioControl, GuestInput, GuestStatus, SessionEvent, input_key_check, lock};

impl RemoteSession {
    pub fn set_software_decoder(&self, on: bool) {
        self.core.software_decoder.store(on, Ordering::Release);
        if let Some(decode) = lock(&self.core.decode).as_ref() {
            decode.set_software_only(on);
        }
    }

    pub fn audio(&self) -> AudioControl {
        self.core.audio.clone()
    }

    pub fn events(&self) -> channel::Receiver<SessionEvent> {
        self.core.events_rx.clone()
    }

    pub fn ledger(&self) -> &Arc<LatencyLedger> {
        &self.core.ledger
    }

    pub fn video_counters(&self) -> crate::stats::VideoCounters {
        self.core.shared.counters.video()
    }

    pub fn fingerprint(&self) -> String {
        self.core.identity.fingerprint()
    }

    pub fn room_code(&self) -> Option<String> {
        lock(&self.core.room_code).clone()
    }

    pub fn epoch(&self) -> u64 {
        self.core.epoch.load(Ordering::Acquire)
    }

    pub fn own_leaf(&self) -> u32 {
        self.core.own_leaf.load(Ordering::Acquire)
    }

    pub fn key_ring(&self) -> MediaKeyRing {
        self.core.ring.clone()
    }

    pub fn sframe(&self) -> bool {
        self.core.sframe
    }

    pub fn guests(&self) -> Vec<GuestStatus> {
        lock(&self.core.guests).values().cloned().collect()
    }

    pub fn link(&self) -> Option<LinkSummary> {
        self.core.link_summary()
    }

    pub fn input(&self) -> GuestInput {
        self.core.guest_input.clone()
    }

    pub fn input_key_check(&self, peer: u32) -> Option<String> {
        lock(&self.core.input_keys).get(&peer).map(input_key_check)
    }

    pub fn summary(&self) -> LatencySummary {
        self.summary.clone().unwrap_or_else(|| self.live_summary())
    }

    pub(super) fn live_summary(&self) -> LatencySummary {
        let mut summary = self.core.ledger.summary();
        summary.link = self.core.link_summary();
        summary
    }

    pub fn is_finished(&self) -> bool {
        self.core.shared.is_finished()
    }

    pub fn wait(&self, timeout: Duration) -> bool {
        self.core.shared.wait(timeout)
    }

    pub fn end_reason(&self) -> Option<SessionError> {
        self.core.end_reason().or_else(|| {
            self.core
                .shared
                .failure()
                .map(|err| SessionError::Media(err.to_string()))
        })
    }

    pub fn chat_epoch(&self) -> Option<u64> {
        lock(&self.core.chat).epoch()
    }

    pub fn chat_key(&self) -> Option<ChatKey> {
        lock(&self.core.chat).newest_key()
    }

    pub fn set_preview(&self, tap: Option<PreviewTap>) {
        *lock(&self.core.shared.preview) = tap.map(Arc::new);
    }

    pub fn set_preview_enabled(&self, enabled: bool) {
        if let Some(tap) = lock(&self.core.shared.preview).as_ref() {
            tap.set_enabled(enabled);
        }
    }
}

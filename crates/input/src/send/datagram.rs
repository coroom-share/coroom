use super::*;

impl Worker {
    pub(super) fn remote_us(&self, at: Instant) -> u32 {
        self.link
            .remote_clock_us(at)
            .map_or(0, |us| (us as u32).max(1))
    }

    pub(super) fn send_batch(&mut self, batch: &mut Batch, now: Instant) {
        let first = batch.first;
        let sent_us = self.remote_us(first.unwrap_or(now));
        let queued_us = first.map_or(0, |first| {
            u16::try_from(now.saturating_duration_since(first).as_micros()).unwrap_or(u16::MAX)
        });
        let repeat = batch.is_empty();
        if self.next_report_repeat().is_some_and(|due| due <= now) {
            self.report_repeated += 1;
            for (slot, data) in &self.reports {
                let sent = batch
                    .pads
                    .iter()
                    .any(|pad| matches!(pad, PadData::Report { slot: kept, .. } if kept == slot));
                if !sent && !batch.pads_full(data.len()) {
                    batch.pads.push(PadData::Report {
                        slot: *slot,
                        data: data.clone(),
                    });
                }
            }
        }
        let count = (batch.events.len() + batch.pads.len()) as u64;
        let resent = self.edges.iter().take_while(|edge| edge.sent > 0).count();
        let dropped = resent.saturating_sub(MAX_EVENTS - batch.events.len());
        for _ in 0..dropped {
            self.edges.pop_front();
            self.edge_first = self.edge_first.wrapping_add(1);
        }
        self.outgoing.clear();
        self.outgoing.extend(
            self.edges
                .iter()
                .take(resent - dropped)
                .map(|edge| edge.event),
        );
        self.outgoing.extend_from_slice(&batch.events);
        let mut cipher = self.cipher.lock().unwrap_or_else(PoisonError::into_inner);
        let seq = cipher.next_seq(Channel::Datagram);
        let Ok(seq32) = u32::try_from(seq) else {
            self.stats.errors.fetch_add(1, Ordering::Relaxed);
            batch.clear();
            return;
        };
        let packet = InputPacketRef {
            seq: seq32,
            sent_us,
            queued_us,
            events: &self.outgoing,
            edge_seq: self.edge_first,
            state: &self.state,
            pads: &batch.pads,
        };
        let sealed = match packet.write_to(&mut self.plain[..]) {
            Ok(plain) => {
                self.sealed.clear();
                self.sealed
                    .extend_from_slice(&datagram_header(cipher.key_id()));
                cipher
                    .seal(Channel::Datagram, seq, plain, &mut self.sealed)
                    .map_err(|err| err.to_string())
            }
            Err(err) => Err(err.to_string()),
        };
        drop(cipher);
        batch.clear();
        for edge in &mut self.edges {
            edge.sent += 1;
            edge.first_sent.get_or_insert(now);
        }
        while self.edges.front().is_some_and(|edge| edge.done(now)) {
            self.edges.pop_front();
            self.edge_first = self.edge_first.wrapping_add(1);
        }
        batch.reserved = self.edges.len().min(MAX_EDGE_REPEATS);
        let result = sealed.and_then(|()| {
            let bytes = self.sealed.len() as u64;
            let capacity = self.sealed.capacity();
            let datagram = std::mem::replace(&mut self.sealed, Vec::with_capacity(capacity));
            self.link.send_datagram(datagram).map(|()| bytes)
        });
        match result {
            Ok(bytes) => {
                self.stats.datagrams.fetch_add(1, Ordering::Relaxed);
                self.stats.events.fetch_add(count, Ordering::Relaxed);
                self.stats.bytes.fetch_add(bytes, Ordering::Relaxed);
                if repeat {
                    self.stats.repeats.fetch_add(1, Ordering::Relaxed);
                }
            }
            Err(err) => {
                debug!(error = %err, "could not send an input datagram");
                self.stats.errors.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.last_sent = Some(now);
        if self.carrying_change {
            self.carrying_change = false;
            self.changed_at = Some(now);
        } else if self.changed_at.is_some() {
            self.repeated += 1;
            if self.repeated >= REPEATS.len() {
                self.changed_at = None;
            }
        }
    }
}

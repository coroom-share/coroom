use super::*;

impl State {
    pub fn nothing_shared(&self) -> bool {
        self.host_sharing == Some(false)
    }

    pub fn video_off_shown(&self) -> bool {
        self.video_off && !self.nothing_shared()
    }

    pub fn voice_only(&self) -> bool {
        self.nothing_shared() || self.video_off
    }

    pub fn input_taken(&self) -> bool {
        self.forwarding || self.immersive
    }

    pub fn motion(&self, app: Motion) -> Motion {
        if self.input_taken() { Motion::OFF } else { app }
    }

    pub fn trying_paths(&self) -> bool {
        self.phase == Phase::Connecting && marks(self)[2] == Mark::Active
    }

    pub fn animating(&self, motion: Motion) -> bool {
        let now = self.now;
        if self.phase == Phase::Connecting {
            return self.trying_paths() && !motion.is_off();
        }
        let motion = self.motion(motion);
        if motion.is_off() {
            return false;
        }
        let bar = self
            .bar_hidden(now, motion)
            .is_some_and(|hidden| hidden > 0.0 || !self.bar_visible(now));
        let panel = self
            .panel_drawn(now, motion)
            .is_some_and(|(_, hidden)| hidden > 0.0 || self.panel.is_none());
        let rows = self
            .talk_since
            .values()
            .any(|at| entered(motion, Token::Panel, *at, now) < 1.0);
        bar || panel || rows || self.cover(now, motion).is_some() || self.stall_leaving(now)
    }

    pub fn next_tick(&self) -> Option<Instant> {
        let now = self.now;
        let mut next: Option<Instant> = None;
        let mut consider = |at: Instant| {
            if at > now {
                next = Some(next.map_or(at, |next| next.min(at)));
            }
        };
        if self.phase == Phase::Video {
            consider(self.bar_until);
            if let Some(at) = self.level_changed_at {
                consider(at + PILL_FLASH);
            }
            if let Some((_, at)) = self.notice {
                consider(at + NOTICE);
            }
        } else if self.feed.has_frame()
            && let Some(estimate) = self.estimate
        {
            consider(estimate.at + ESTIMATE_DWELL);
        }
        for at in self.stall_deadlines().into_iter().flatten() {
            consider(at);
        }
        if let Some(reconnecting) = &self.reconnecting {
            let wait = reconnecting.at.saturating_duration_since(now);
            if !wait.is_zero() {
                consider(reconnecting.at - Duration::from_secs(wait.as_secs()));
            }
        }
        next
    }

    pub fn added_ms(&self) -> Option<f64> {
        let total = &self.stats.as_ref()?.summary.total;
        (total.samples > 0).then(|| total.p50_us as f64 / 1000.0)
    }

    pub fn rtt_ms(&self) -> Option<f64> {
        let link = self.stats.as_ref()?.summary.link.as_ref()?;
        (link.rtt_ms > 0.0).then_some(link.rtt_ms)
    }

    pub fn level(&self) -> Option<QualityLevel> {
        self.rtt_ms().map(|rtt| stats::latency(rtt).1)
    }
}

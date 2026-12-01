use super::*;

pub(super) fn entered(motion: Motion, token: Token, since: Instant, now: Instant) -> f32 {
    let duration = motion.duration(token);
    if duration.is_zero() {
        return 1.0;
    }
    let t = (now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32())
        .clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        token.easing().value(t)
    }
}

pub(super) fn gone(motion: Motion, token: Token, since: Instant, now: Instant) -> f32 {
    let duration = motion.exit_duration(token);
    if duration.is_zero() {
        return 1.0;
    }
    let t = (now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32())
        .clamp(0.0, 1.0);
    if t >= 1.0 { 1.0 } else { EXIT_EASING.value(t) }
}

impl State {
    pub fn bar_visible(&self, now: Instant) -> bool {
        self.phase == Phase::Video
            && !self.immersive
            && (now < self.bar_until
                || self.panel.is_some()
                || self.sound_menu
                || self.reconnecting.is_some()
                || self.unreachable
                || self.video_off)
    }

    pub fn bar_hidden(&self, now: Instant, motion: Motion) -> Option<f32> {
        if self.bar_visible(now) {
            return Some(1.0 - entered(motion, Token::Panel, self.bar_shown_at, now));
        }
        if self.phase != Phase::Video || self.immersive || self.bar_until <= self.bar_shown_at {
            return None;
        }
        let gone = gone(motion, Token::Panel, self.bar_until, now);
        (gone < 1.0).then_some(gone)
    }

    pub fn panel_drawn(&self, now: Instant, motion: Motion) -> Option<(Tab, f32)> {
        if let Some(tab) = self.panel {
            return Some((tab, 1.0 - entered(motion, Token::Panel, self.panel_at, now)));
        }
        let (tab, since) = self.closing?;
        let gone = gone(motion, Token::Panel, since, now);
        (gone < 1.0).then_some((tab, gone))
    }

    pub fn cover(&self, now: Instant, motion: Motion) -> Option<f32> {
        let shown = entered(motion, Token::Screen, self.video_at?, now);
        (shown < 1.0).then_some(1.0 - shown)
    }

    pub fn notice(&self, now: Instant) -> Option<Notice> {
        self.notice
            .filter(|(_, at)| now.saturating_duration_since(*at) < NOTICE)
            .map(|(notice, _)| notice)
    }

    pub fn pill_visible(&self, now: Instant, fullscreen: bool) -> bool {
        self.phase == Phase::Video
            && !self.immersive
            && (!fullscreen || self.bar_visible(now) || self.pill_flash(now))
    }

    pub fn pill_flash(&self, now: Instant) -> bool {
        self.level_changed_at
            .is_some_and(|at| now.saturating_duration_since(at) < PILL_FLASH)
    }

    pub(super) fn reveal_bar(&mut self, now: Instant) {
        if !self.bar_visible(now) && self.bar_hidden(now, Motion::FULL).is_none() {
            self.bar_shown_at = now;
        }
        self.bar_until = now + motion::BAR_HIDE;
    }

    pub fn pointer_moved(&mut self, now: Instant) {
        if !self.immersive {
            self.reveal_bar(now);
        }
    }

    pub(super) fn enter_video(&mut self, now: Instant) {
        self.phase = Phase::Video;
        self.video_at = Some(now);
        self.reveal_bar(now);
    }

    pub fn tick(&mut self, now: Instant) {
        self.now = now;
        if self.phase == Phase::Connecting && self.nothing_shared() {
            self.enter_video(now);
        }
        if self.phase == Phase::Connecting
            && self.feed.has_frame()
            && self
                .estimate
                .is_none_or(|estimate| now.duration_since(estimate.at) >= ESTIMATE_DWELL)
        {
            self.enter_video(now);
        }
    }

    pub(super) fn set_immersive(&mut self, immersive: bool, now: Instant) {
        if self.immersive == immersive {
            return;
        }
        self.immersive = immersive;
        if immersive {
            self.bar_until = now;
            self.sound_menu = false;
            self.notice = Some((Notice::Immersive, now));
        } else {
            let notice = if self.forwarding {
                Notice::Taken
            } else {
                Notice::Released
            };
            self.notice = Some((notice, now));
            self.reveal_bar(now);
        }
    }

    pub(super) fn set_forwarding(&mut self, forwarding: bool, now: Instant) {
        if self.forwarding == forwarding {
            return;
        }
        self.forwarding = forwarding;
        if forwarding {
            self.sound_menu = false;
            if !self.immersive {
                self.notice = Some((Notice::Taken, now));
            }
        } else {
            self.notice = Some((Notice::Released, now));
        }
    }
}

use super::*;

pub const SEEN_STILLS: usize = 48;

#[derive(Debug, Default)]
pub struct Pictures {
    pub tray: Vec<Attachment>,
    pub dropping: bool,
    pub outgoing: Vec<Outgoing>,
    pub viewer: Option<Viewer>,
    pub(in crate::ui::screens::chat) send_when_ready: bool,
    pub(super) spare: VecDeque<Offered>,
    pub(super) pasting: Option<Pasting>,
    pub(super) picking: Option<u64>,
    pub(super) cancelled: BTreeSet<u64>,
    pub(super) seen: BTreeMap<ChatImageId, Seen>,
    pub(super) early: BTreeMap<ChatImageId, ChatImageState>,
    pub shown: BTreeSet<ChatImageId>,
    pub(super) reels: BTreeMap<(ChatImageId, Spot), Reel>,
    pub(super) larges: Vec<Large>,
    next_ticket: u64,
    uses: u64,
}

impl Pictures {
    pub(super) fn ticket(&mut self) -> u64 {
        self.next_ticket += 1;
        self.next_ticket
    }

    pub(in crate::ui::screens::chat) fn emptied(self) -> Self {
        Self {
            next_ticket: self.next_ticket,
            ..Self::default()
        }
    }

    pub(in crate::ui::screens::chat) fn forget(&mut self, id: ChatImageId) {
        self.seen.remove(&id);
        self.shown.remove(&id);
        self.reels.retain(|(reel, _), _| *reel != id);
        self.viewer.take_if(|viewer| viewer.id == id);
    }

    pub fn preparing(&self) -> bool {
        self.tray.iter().any(|item| item.ready.is_none())
    }

    pub fn has_room(&self) -> bool {
        self.tray.len() < TRAY_MAX
    }

    pub fn can_pick(&self) -> bool {
        self.has_room() && self.picking.is_none()
    }

    pub fn seen(&self, id: ChatImageId) -> Option<&Seen> {
        self.seen.get(&id)
    }

    pub fn is_ready(&self, id: ChatImageId) -> bool {
        self.seen(id)
            .is_some_and(|seen| matches!(seen.state, ChatImageState::Ready))
    }

    pub fn progress(&self, outgoing: &Outgoing) -> f32 {
        match outgoing.id.and_then(|id| self.early.get(&id)) {
            Some(ChatImageState::Sending { sent, total }) => fraction(*sent, *total),
            Some(ChatImageState::Ready) => 1.0,
            _ => 0.0,
        }
    }

    pub(super) fn show(&mut self, shown: BTreeSet<ChatImageId>) {
        self.uses += 1;
        for id in self.shown.union(&shown) {
            if let Some(seen) = self.seen.get_mut(id) {
                seen.used = self.uses;
            }
        }
        self.shown = shown;
    }

    pub(in crate::ui::screens::chat) fn develop(&mut self, id: ChatImageId, still: Option<Still>) {
        self.uses += 1;
        if let Some(seen) = self.seen.get_mut(&id) {
            if still.is_some() {
                seen.blur = Asked::Not;
            }
            seen.still = still.map_or(Asked::Failed, Asked::Here);
            seen.used = self.uses;
        }
        self.trim();
    }

    fn trim(&mut self) {
        let busy = self.viewer.as_ref().map(|viewer| viewer.id);
        while self
            .seen
            .values()
            .filter(|seen| seen.still.here().is_some())
            .count()
            > SEEN_STILLS
        {
            let shown = &self.shown;
            let oldest = self
                .seen
                .iter_mut()
                .filter(|(id, seen)| {
                    seen.still.here().is_some() && !shown.contains(id) && busy != Some(**id)
                })
                .min_by_key(|(_, seen)| seen.used);
            match oldest {
                Some((_, seen)) => seen.still = Asked::Not,
                None => return,
            }
        }
    }

    pub(super) fn keep(&mut self, wanted: &BTreeSet<ChatImageId>) {
        self.seen.retain(|id, _| wanted.contains(id));
        self.shown.retain(|id| wanted.contains(id));
        self.reels.retain(|(id, _), _| wanted.contains(id));
        self.viewer.take_if(|viewer| !wanted.contains(&viewer.id));
        let sending: BTreeSet<ChatImageId> =
            self.outgoing.iter().filter_map(|item| item.id).collect();
        self.early.retain(|id, _| sending.contains(id));
    }
}

pub fn fraction(done: u32, total: u32) -> f32 {
    if total == 0 {
        0.0
    } else {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    }
}

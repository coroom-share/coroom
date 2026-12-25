use super::*;

#[derive(Debug)]
pub struct State {
    pub open: bool,
    pub ready: bool,
    pub entries: Vec<Entry>,
    pub(super) next_seq: u64,
    pub show_all: bool,
    pub draft: text_editor::Content<Renderer>,
    pub composing: bool,
    pub unread: usize,
    pub bubbles: Vec<Bubble>,
    pub error: Option<String>,
    pub pending: Option<String>,
    pub confirm_clear: bool,
    pub window_focused: bool,
    pub room: Option<String>,
    pub host_name: Option<String>,
    pub pictures: Pictures,
    pub(super) members: Vec<RoomMember>,
    pub(super) joined: bool,
    pub(super) allowed: Option<Allowed>,
    pub(super) guests: BTreeMap<u32, (String, Permissions)>,
    pub(super) last_sound: Option<Instant>,
    pub(super) utc_offset: Option<(i64, Instant)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            ready: false,
            entries: Vec::new(),
            next_seq: 0,
            show_all: false,
            draft: text_editor::Content::new(),
            composing: false,
            unread: 0,
            bubbles: Vec::new(),
            error: None,
            pending: None,
            confirm_clear: false,
            window_focused: true,
            room: None,
            host_name: None,
            pictures: Pictures::default(),
            members: Vec::new(),
            joined: false,
            allowed: None,
            guests: BTreeMap::new(),
            last_sound: None,
            utc_offset: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Toggle,
    Open,
    Close,
    Escape,
    Edit(text_editor::Action),
    Send,
    Composing(bool),
    WindowFocused(bool),
    AskClear,
    ConfirmClear,
    CancelClear,
    ShowOlder,
    Picture(PictureMsg),
}

impl State {
    pub fn takes_escape(&self) -> bool {
        self.composing
    }

    pub fn next_tick(&self, _now: Instant) -> Option<Instant> {
        self.bubbles.first().map(|bubble| bubble.at + BUBBLE_LIFE)
    }

    pub fn tick(&mut self, now: Instant) {
        self.bubbles
            .retain(|bubble| now.duration_since(bubble.at) < BUBBLE_LIFE);
    }

    pub(super) fn reset(&mut self) {
        let window_focused = self.window_focused;
        let utc_offset = self.utc_offset;
        let pictures = std::mem::take(&mut self.pictures).emptied();
        *self = Self {
            window_focused,
            utc_offset,
            pictures,
            ..Self::default()
        };
    }

    fn local(&mut self, now: Instant, at_unix_ms: u64) -> (i64, i64) {
        let unix_s = i64::try_from(at_unix_ms / 1000).unwrap_or(i64::MAX / 2);
        let offset = match self.utc_offset {
            Some((offset, at)) if now.duration_since(at) < CLOCK_REFRESH => offset,
            _ => {
                let offset = crate::localtime::utc_offset(unix_s);
                self.utc_offset = Some((offset, now));
                offset
            }
        };
        (unix_s, offset)
    }

    pub(super) fn clock(&mut self, now: Instant, at_unix_ms: u64) -> String {
        let (unix_s, offset) = self.local(now, at_unix_ms);
        crate::localtime::hhmm(unix_s, offset)
    }

    pub(super) fn file_name(
        &mut self,
        now: Instant,
        at_unix_ms: u64,
        place: usize,
        format: ChatImageFormat,
    ) -> String {
        let (unix_s, offset) = self.local(now, at_unix_ms);
        let stamp = crate::localtime::stamp(unix_s, offset);
        let extension = extension(format);
        match place {
            0 => format!("coroom-{stamp}.{extension}"),
            _ => format!("coroom-{stamp}-{}.{extension}", place + 1),
        }
    }

    pub fn set_utc_offset(&mut self, offset: i64, now: Instant) {
        self.utc_offset = Some((offset, now));
    }

    pub(super) fn take_seq(&mut self) -> u64 {
        self.next_seq += 1;
        self.next_seq - 1
    }

    pub(super) fn give_back(&mut self, text: &str) {
        if !text.is_empty() && self.draft.text().trim().is_empty() {
            self.pictures.send_when_ready = false;
            self.draft = text_editor::Content::with_text(text);
            let end = text_editor::Action::Move(text_editor::Motion::DocumentEnd);
            self.draft.perform(end);
        }
    }

    pub(super) fn requeue_outgoing(&mut self) {
        for item in &mut self.pictures.outgoing {
            item.place = None;
        }
        self.settle();
    }

    pub(super) fn push(&mut self, mut entry: Entry) {
        entry.set_seq(self.take_seq());
        self.entries.push(entry);
        if self.entries.len() > ENTRIES_MAX {
            let extra = self.entries.len() - ENTRIES_MAX;
            for entry in self.entries.drain(..extra) {
                if let Some(id) = entry.picture() {
                    self.pictures.forget(id);
                }
            }
        }
    }

    pub(super) fn system(&mut self, now: Instant, spans: Vec<(String, bool)>) {
        let at_unix_ms = unix_ms_now();
        let clock = self.clock(now, at_unix_ms);
        self.push(Entry::System {
            seq: 0,
            spans,
            at_unix_ms,
            clock,
        });
    }

    pub(super) fn message(&mut self, now: Instant, line: ChatLine) {
        let clock = self.clock(now, line.at_unix_ms);
        let pieces = pieces(&line.text);
        self.push(Entry::Message {
            seq: 0,
            line,
            pieces,
            clock,
        });
    }
}

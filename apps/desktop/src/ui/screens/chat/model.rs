use super::*;

pub const INPUT_ID: &str = "chat-input";
pub const BUBBLE_LIFE: Duration = Duration::from_secs(5);
pub const BUBBLES_SHOWN: usize = 3;
pub const ENTRIES_MAX: usize = 500;
pub const ENTRIES_SHOWN: usize = 150;
pub const COUNTER_FROM: usize = CHAT_TEXT_MAX_CHARS - 200;
pub(super) const SOUND_GAP: Duration = Duration::from_secs(1);
pub(super) const CLOCK_REFRESH: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub range: std::ops::Range<usize>,
    pub link: Option<String>,
}

pub fn pieces(text: &str) -> Vec<Piece> {
    let base = text.as_ptr() as usize;
    segments(text)
        .into_iter()
        .map(|(piece, link)| {
            let start = piece.as_ptr() as usize - base;
            Piece {
                range: start..start + piece.len(),
                link,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Message {
        seq: u64,
        line: ChatLine,
        pieces: Vec<Piece>,
        clock: String,
    },
    System {
        seq: u64,
        spans: Vec<(String, bool)>,
        at_unix_ms: u64,
        clock: String,
    },
}

impl Entry {
    pub(super) fn at_unix_ms(&self) -> u64 {
        match self {
            Entry::Message { line, .. } => line.at_unix_ms,
            Entry::System { at_unix_ms, .. } => *at_unix_ms,
        }
    }

    pub(super) fn picture(&self) -> Option<ChatImageId> {
        match self {
            Entry::Message { line, .. } => Some(line.image.as_ref()?.id),
            Entry::System { .. } => None,
        }
    }

    pub(super) fn seq(&self) -> u64 {
        match self {
            Entry::Message { seq, .. } | Entry::System { seq, .. } => *seq,
        }
    }

    pub(super) fn set_seq(&mut self, value: u64) {
        match self {
            Entry::Message { seq, .. } | Entry::System { seq, .. } => *seq = value,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bubble {
    pub line: ChatLine,
    pub at: Instant,
}

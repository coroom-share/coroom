use iced_core::widget::Id;

use super::*;

#[derive(Debug, Clone)]
pub struct Attachment {
    pub ticket: u64,
    pub ready: Option<Arc<Ready>>,
}

#[derive(Debug)]
pub struct Ready {
    pub picture: Arc<Picture>,
    pub still: Still,
}

impl Ready {
    pub fn is_animated(&self) -> bool {
        self.picture.format == Format::Gif
    }
}

#[derive(Debug, Clone)]
pub struct Outgoing {
    pub ticket: u64,
    pub place: Option<u64>,
    pub id: Option<ChatImageId>,
    pub ready: Arc<Ready>,
    pub text: String,
    pub pieces: Vec<Piece>,
    pub clock: String,
    pub failed: Option<String>,
}

impl Outgoing {
    pub(super) fn parcel(&self) -> Parcel {
        Parcel {
            ticket: self.ticket,
            picture: Arc::clone(&self.ready.picture),
            text: self.text.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub enum Asked<T> {
    #[default]
    Not,
    Pending,
    Here(T),
    Failed,
}

impl<T> Asked<T> {
    pub fn here(&self) -> Option<&T> {
        match self {
            Asked::Here(value) => Some(value),
            _ => None,
        }
    }

    pub(super) fn ask(&mut self) -> bool {
        let wanted = matches!(self, Asked::Not);
        if wanted {
            *self = Asked::Pending;
        }
        wanted
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Broken,
    NotLoaded,
    Gone,
}

#[derive(Debug, Clone)]
pub struct Seen {
    pub picture: ChatPicture,
    pub state: ChatImageState,
    pub expected: bool,
    pub blur: Asked<Still>,
    pub still: Asked<Still>,
    pub place: Id,
    pub(super) used: u64,
}

impl Seen {
    pub fn new(picture: ChatPicture, state: ChatImageState, expected: bool) -> Self {
        Self {
            picture,
            state,
            expected,
            blur: Asked::Not,
            still: Asked::Not,
            place: Id::unique(),
            used: 0,
        }
    }

    pub fn face(&self) -> Option<&Still> {
        self.still.here().or(self.blur.here())
    }

    pub fn trouble(&self) -> Option<Trouble> {
        match self.state {
            ChatImageState::Failed(ChatImageFailure::Invalid) => Some(Trouble::Broken),
            _ if matches!(self.still, Asked::Failed) => Some(Trouble::Broken),
            ChatImageState::Failed(_) => Some(Trouble::NotLoaded),
            ChatImageState::Gone => Some(Trouble::Gone),
            _ => None,
        }
    }

    pub fn on_click(&self) -> Option<PictureMsg> {
        let id = self.picture.id;
        match self.state {
            _ if self.trouble().is_some() => None,
            ChatImageState::Waiting if self.still.here().is_none() => Some(PictureMsg::Fetch(id)),
            ChatImageState::Waiting | ChatImageState::Ready => Some(PictureMsg::Open(id)),
            _ => None,
        }
    }
}

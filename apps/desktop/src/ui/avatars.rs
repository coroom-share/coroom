use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use coroom_ui::Element;
use coroom_ui::avatar::{AvatarImage, avatar_with};
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::{SvgClass, TextClass};
use coroom_ui::theme::Tone;
use coroom_ui::widget::{self as ui, Kind};
use iced_core::Alignment;
use iced_core::text::Wrapping;
use iced_widget::Row;

use super::app::{App, Effect, Event, Load, Message};
use super::backend::Notify;
use crate::account::{self, Session};
use crate::avatar::{self, DiskCache};

mod fetch;
pub use fetch::*;

mod view;
pub use view::*;

pub const SETTINGS_SIDE: f32 = 48.0;

const ICON_SIDE: f32 = 22.0;

#[derive(Debug, Default)]
pub struct Store {
    images: HashMap<u64, AvatarImage>,
    pending: HashSet<u64>,
    failed: HashSet<u64>,
    unreachable: HashSet<u64>,
    pub busy: bool,
    pub error: Option<String>,
}

impl Store {
    pub fn get(&self, version: Option<u64>) -> Option<&AvatarImage> {
        self.images.get(&version?)
    }

    pub fn loaded(&mut self, version: u64, image: Result<AvatarImage, Unavailable>) {
        self.pending.remove(&version);
        match image {
            Ok(image) => {
                self.images.insert(version, image);
            }
            Err(Unavailable::Unusable) => {
                self.failed.insert(version);
            }
            Err(Unavailable::Unreachable) => {
                self.unreachable.insert(version);
            }
        }
    }

    pub fn retry_unreachable(&mut self) {
        self.unreachable.clear();
    }

    pub fn missing(&mut self, wanted: impl IntoIterator<Item = (u64, u64)>) -> Vec<(u64, u64)> {
        let mut out = Vec::new();
        for (user, version) in wanted {
            if user == 0
                || self.images.contains_key(&version)
                || self.pending.contains(&version)
                || self.failed.contains(&version)
                || self.unreachable.contains(&version)
            {
                continue;
            }
            self.pending.insert(version);
            out.push((user, version));
        }
        out
    }

    pub fn insert(&mut self, version: u64, image: AvatarImage) {
        self.pending.remove(&version);
        self.images.insert(version, image);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    Unusable,
    Unreachable,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Pick,
    Remove,
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    if app.avatars.busy || app.account.is_none() {
        return Vec::new();
    }
    app.avatars.error = None;
    match msg {
        Msg::Pick => vec![Effect::PickAvatar],
        Msg::Remove => {
            app.avatars.busy = true;
            vec![Effect::RemoveAvatar]
        }
    }
}

#[cfg(test)]
mod tests;

mod events;
pub use events::*;

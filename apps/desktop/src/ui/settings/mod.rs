use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use coroom_session::input::gamepad::PadChoice;
use coroom_ui::motion::Motion;
use serde::{Deserialize, Serialize};

use super::tones::Builtin;

mod appearance;
mod audio;
mod codecs;
mod model;
mod network;
mod notifications;
mod paths;
mod room;
mod shortcuts;
mod sounds;
mod video;

pub use appearance::*;
pub use audio::*;
pub use codecs::*;
pub use model::*;
pub use network::*;
pub use notifications::*;
pub use paths::*;
pub use room::*;
pub use shortcuts::*;
pub use sounds::*;
pub use video::*;

#[cfg(test)]
mod tests;

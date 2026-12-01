use std::path::PathBuf;
use std::time::{Duration, Instant};

use coroom_session::audio::AudioError;
use coroom_session::capture::ShareKind;
use coroom_session::codec::Codec;
use coroom_session::input::gamepad::PadChoice;
use coroom_session::remote::audio::{AudioIssue, DeviceSwitchError};
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::api::Devices;
use coroom_ui::Element;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::{
    ButtonClass, ContainerClass, InputClass, ProgressClass, SliderClass, Surface, SvgClass,
    TextClass,
};
use coroom_ui::tag;
use coroom_ui::theme::{Accent, Tone};
use coroom_ui::tokens::{size, space, text as type_size};
use coroom_ui::widget::{self as ui, Kind};
use iced_core::alignment::{Horizontal, Vertical};
use iced_core::text::Wrapping;
use iced_core::widget::Id;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, Row, button, container, progress_bar, row, text, text_input};

use crate::portal::{REMEMBERS_SHARE_PERMISSION, RestoreTokens};
use crate::ui::app::{
    App, AudioDevice, Dialog, Effect, Event, Load, Message, MicTest, MicTestError, Page, Screen,
    VideoSupport,
};
use crate::ui::avatars;
use crate::ui::screens::{diagnostics, host, login};
use crate::ui::settings::{
    CodecChoice, DEFAULT_INTERFACE_VOLUME, DEFAULT_NOTIFICATION_VOLUME, DEFAULT_VOICE_VOLUME,
    DecoderChoice, FPS_CHOICES, MAX_VOICE_VOLUME, MotionChoice, QualityPreset, Resolution,
    Shortcuts, SoundChoice, SoundEvent, ThemeChoice, Video, VideoOption, VoiceMode, When,
    voice_gain,
};
use crate::ui::tones::Builtin;
use crate::update::{Channel, NoticeOnly, Progress, Stage};
use host::{
    chroma_hint_for as chroma_hint, codec_choices, codec_of, encoder_choices,
    hdr_hint_for as hdr_hint, pick, preset_help, preset_name, preset_short, resolution_label,
};

mod audio_devices;
mod audio_texts;
mod beside;
mod events;
mod pages;
mod picks;
mod rows;
pub(crate) mod shots;
mod state;
mod texts;
mod tick;
mod update;
mod view;

use audio_devices::*;
pub(crate) use audio_texts::*;
pub use events::*;
pub use pages::*;
use picks::*;
pub use rows::*;
pub use state::*;
pub use texts::*;
pub use tick::*;
pub use update::*;
pub use view::*;

#[cfg(test)]
mod tests;

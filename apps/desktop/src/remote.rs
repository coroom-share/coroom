use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use coroom_render::NullPresenter;
use coroom_session::audio::apps::AppFilter;
use coroom_session::audio::processing::ProcessingOptions;
use coroom_session::audio::synthetic::{CaptureSink, ToneSource};
use coroom_session::audio::{AudioFormat, AudioSink, AudioSource, GameCapture};
use coroom_session::codec::{Backend, Codec, DecodeOutput, DecoderBackend, DecoderSet, EncoderSet};
use coroom_session::input::inject::{SinkOptions, platform_sink};
use coroom_session::input::script::{InputScript, ScriptReport};
use coroom_session::latency::{LatencyLedger, LatencySummary};
use coroom_session::loopback::{FrameSink, LoopbackConfig};
use coroom_session::remote::{
    ChatLine, GuestAudio, GuestInput, GuestStatus, HostAudio, RemoteConfig, RemoteSession,
    SessionEvent, TalkMode, VoiceInput, eis_provider, permissions_label,
};
use coroom_session::{GuestId, Permissions, Session};
use coroom_transport::crypto::{FileStore, Identity, IdentityStore, KeyringStore};
use coroom_transport::proto::signal::{Activity, SignalMessage};
use coroom_transport::{Endpoint, EndpointOptions, SignalClient};

use crate::account::{self, AccountOptions, AccountStorage, AccountStore};
use crate::probe::{PresenterSink, ProbeOptions, Source, make_capturer};

mod net;
pub use net::*;

mod events;
pub use events::*;

mod console;
pub use console::*;

mod apply;
pub use apply::*;

mod host_console;
pub use host_console::*;

mod join_console;
pub use join_console::*;

mod picture;
pub use picture::*;

mod audio;
pub use audio::*;

mod host;
mod pad_note;
mod room_error;
mod warning_text;
pub use host::*;
pub use pad_note::{guest_pad_note, host_pad_note};
pub use room_error::{RoomError, chat_text, relay_text, session_text};
pub use warning_text::warning_text;

mod join;
pub use join::*;

mod invitation;
pub use invitation::*;

mod headless;
pub use headless::*;

#[cfg(test)]
mod tests;

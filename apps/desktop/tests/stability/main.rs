use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use coroom_desktop::ui::app::{App, Event, Message};
use coroom_desktop::ui::screens::{chat, guest};
use coroom_desktop::ui::shots::{ShotRenderer, scenes};
use coroom_session::latency::AudioSummary;
use coroom_session::remote::{ChatAuthor, ChatLine, RoomMember, SessionEvent};
use coroom_ui::theme::Tone;
use coroom_ui::widget as ui;
use coroom_ui::{Element, Renderer};
use iced_core::widget::Id;
use iced_core::widget::operation::{self, Operation};
use iced_core::{Length, Rectangle, Size, Vector};
use iced_runtime::user_interface::{Cache, UserInterface};
use iced_widget::{container, row};

pub(crate) const VIEWPORT: Size = Size::new(1100.0, 380.0);

pub(crate) const OFFSET: f32 = 60.0;

static SERIAL: Mutex<()> = Mutex::new(());

pub(crate) fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn shots() -> Option<ShotRenderer> {
    coroom_ui::font::Fonts::detect(Some("Inter 11"));
    match ShotRenderer::new() {
        Ok(shots) => Some(shots),
        Err(err) => {
            eprintln!("sin prueba de estabilidad: {err}");
            None
        }
    }
}

mod layers;
mod probe;
mod rows;
mod scroll;

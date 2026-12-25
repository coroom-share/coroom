use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use coroom_render::hdr::HdrOutput;
use coroom_render::wgpu::{GpuContext, HdrSurface, configure_surface, create_instance};
use coroom_session::input::capture::{Action, CaptureMode, InputCapture, ShortcutKeys};
use coroom_session::input::gamepad::{ConnectedPad, GamepadCapture, PadLink};
use coroom_session::input::keymap::keycode_from_name;
use coroom_transport::crypto::Identity;
use coroom_ui::font::Fonts;
use iced_core::clipboard::Kind;
use iced_core::widget::{Id, operation};

use iced_core::event::Status;
use iced_core::{
    Clipboard as _, Color, Event as UiEvent, Font, InputMethod, Pixels, Size, mouse, renderer,
    window,
};
use iced_runtime::user_interface::{self, UserInterface};
use iced_wgpu::graphics::shell::Notifier;
use iced_wgpu::graphics::{Shell, Viewport};
use iced_wgpu::{Engine, Renderer, wgpu};
use iced_winit::conversion;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{DeviceEvent, DeviceId, ElementState, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use super::app::{App, Effect, Message, Page, Screen, Shortcut};
use super::backend::{Backend, GuestControls, Notify};
use super::compose::{Compositor, Present};
use super::controllers;
use super::pacing::{self, FrameClock, NextFrame};
use super::screens::chat;
use super::screens::guest::{self, Phase};
use super::screens::settings as settings_screen;
use super::settings::{self, Settings, Shortcuts};
use super::system;
use crate::clip::drops::Drops;
use crate::clip::window::Clipboard;
use crate::probe::{ProbeOptions, decode_output_for};
use crate::remote::{Ended, JoinOptions};

mod effects;

mod input;

mod video;

mod shortcuts;

mod events;

mod window_state;

mod frame;

mod state;

mod open;

mod handler;
pub use handler::*;

mod operate;

mod pictures;

mod keys;
pub use keys::*;

pub const TITLE: &str = "Coroom";

const INPUT_SYNC: Duration = Duration::from_millis(100);

pub enum Launch {
    App,
    Probe(ProbeOptions),
    Join {
        identity: Box<Identity>,
        options: Box<JoinOptions>,
    },
}

#[derive(Debug)]
enum UserEvent {
    Message(Box<Message>),
    Redraw,
}

struct WindowInput {
    controls: GuestControls,
    capture: InputCapture,
    gamepads: Option<GamepadCapture>,
    pads_error: Option<String>,
    pads: Option<(Vec<ConnectedPad>, guest::PadLink)>,
    confined: bool,
    mode: CaptureMode,
    forwarding: bool,
}

struct Ready {
    window: Arc<Window>,
    gpu: GpuContext,
    compositor: Arc<Compositor>,
    render_format: wgpu::TextureFormat,
    hdr_requested: bool,
    vsync_applied: bool,
    renderer: Renderer,
    shell: Shell,
    viewport: Viewport,
    cache: user_interface::Cache,
    clipboard: Clipboard,
    cursor: mouse::Cursor,
    modifiers: ModifiersState,
    app: App,
    backend: Backend,
    input: Option<WindowInput>,
    resized: bool,
    redraw_at: Option<Instant>,
    next_sync: Instant,
    controllers: controllers::Reader,
    ime: Option<(iced_core::Rectangle, iced_core::input_method::Purpose)>,
    interaction: mouse::Interaction,
    pointer_hidden: bool,
    pressing: bool,
    quit: bool,
    pending: Vec<UiEvent>,
    drops: Drops,
    idle_inhibit: Option<crate::inhibit::IdleInhibitor>,
    clock: FrameClock,
    last_frame: Instant,
    video_fallback: Option<Instant>,
    ui_frame: bool,
}

struct Pass {
    messages: Vec<Message>,
    typing: bool,
    state: Option<(mouse::Interaction, window::RedrawRequest, InputMethod)>,
    statuses: Vec<Status>,
}

struct Runner {
    launch: Option<Launch>,
    proxy: EventLoopProxy<UserEvent>,
    ready: Option<Ready>,
    error: Option<String>,
    result: Option<Ended>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Runner {
    fn exit_if_done(&mut self, event_loop: &ActiveEventLoop) {
        let Some(ready) = self.ready.as_ref() else {
            return;
        };
        if ready.compositor.rejected() {
            self.error = Some(t!(
                "runner-gpu-already-not-can-show-window",
                gpu = ready.gpu.adapter_summary().name.clone()
            ));
            event_loop.exit();
        } else if ready.should_exit() {
            event_loop.exit();
        }
    }
}

#[cfg(test)]
mod tests;

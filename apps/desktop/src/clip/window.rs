use std::sync::Arc;

use iced_core::clipboard::Kind;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use super::DropEvent;
#[cfg(target_os = "linux")]
use super::linux;

pub type Listener = Arc<dyn Fn(DropEvent) + Send + Sync>;

pub struct Clipboard {
    #[cfg(target_os = "linux")]
    wayland: Option<linux::Device>,
    text: iced_winit::Clipboard,
    _window: Arc<Window>,
}

impl Clipboard {
    pub fn connect(window: Arc<Window>, display: OwnedDisplayHandle, drops: Listener) -> Self {
        #[cfg(target_os = "linux")]
        let wayland = linux::connect(display, drops);
        #[cfg(not(target_os = "linux"))]
        let _ = (display, drops);
        Self {
            #[cfg(target_os = "linux")]
            wayland,
            text: iced_winit::Clipboard::connect(Arc::clone(&window)),
            _window: window,
        }
    }
}

impl iced_core::Clipboard for Clipboard {
    fn read(&self, kind: Kind) -> Option<String> {
        #[cfg(target_os = "linux")]
        if let Some(wayland) = &self.wayland {
            return wayland.shared.read_text();
        }
        self.text.read(kind)
    }

    fn write(&mut self, kind: Kind, contents: String) {
        #[cfg(target_os = "linux")]
        if let Some(wayland) = &self.wayland {
            return wayland.shared.write_text(contents);
        }
        self.text.write(kind, contents);
    }
}

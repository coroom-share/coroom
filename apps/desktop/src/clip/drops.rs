use std::path::PathBuf;

use winit::event::WindowEvent;

use crate::clip::{DropEvent, Offered};

#[cfg(test)]
mod tests;

#[derive(Debug, Default)]
pub struct Drops {
    deaf: bool,
    hovering: bool,
    files: Vec<PathBuf>,
}

impl Drops {
    pub fn of_window() -> Self {
        Self {
            deaf: cfg!(target_os = "linux"),
            ..Self::default()
        }
    }

    pub fn window_event(&mut self, event: &WindowEvent) -> Option<DropEvent> {
        if self.deaf {
            return None;
        }
        match event {
            WindowEvent::HoveredFile(_) => {
                (!std::mem::replace(&mut self.hovering, true)).then_some(DropEvent::Entered)
            }
            WindowEvent::HoveredFileCancelled | WindowEvent::CursorMoved { .. } => {
                std::mem::take(&mut self.hovering).then_some(DropEvent::Left)
            }
            WindowEvent::DroppedFile(path) => {
                self.hovering = false;
                self.files.push(path.clone());
                None
            }
            _ => None,
        }
    }

    pub fn flush(&mut self) -> Option<DropEvent> {
        let files = std::mem::take(&mut self.files);
        (!files.is_empty())
            .then(|| DropEvent::Dropped(files.into_iter().map(Offered::File).collect()))
    }
}

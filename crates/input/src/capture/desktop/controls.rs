use super::*;

impl InputCapture {
    pub fn push_to_talk_key(
        &mut self,
        physical: PhysicalKey,
        pressed: bool,
        repeat: bool,
    ) -> Option<Vec<Action>> {
        let PhysicalKey::Code(code) = physical else {
            return None;
        };
        if self.push_to_talk != Some(code) {
            return None;
        }
        if repeat || pressed == self.talking {
            return Some(Vec::new());
        }
        self.talking = pressed;
        Some(vec![Action::PushToTalk(pressed)])
    }

    pub fn set_push_to_talk(&mut self, key: Option<KeyCode>) {
        self.push_to_talk = key;
        self.talking = false;
    }

    pub fn set_shortcuts(&mut self, shortcuts: ShortcutKeys) {
        self.shortcuts = shortcuts;
    }

    pub fn set_modifiers(&mut self, ctrl: bool, alt: bool) {
        if !ctrl {
            self.ctrl = [false; 2];
        } else if !self.ctrl.iter().any(|down| *down) {
            self.ctrl[0] = true;
        }
        if !alt {
            self.alt = [false; 2];
        }
        self.system_alt = alt;
    }

    pub(super) fn ctrl_alt(&self) -> bool {
        self.ctrl.iter().any(|down| *down) && (self.alt[0] || self.system_alt)
    }

    pub fn set_immersive(&mut self, immersive: bool) -> Vec<Action> {
        let wanted = if immersive {
            CaptureMode::Immersive
        } else {
            CaptureMode::Desktop
        };
        if wanted == self.mode {
            return Vec::new();
        }
        self.toggle_mode()
    }

    pub(super) fn toggle_mode(&mut self) -> Vec<Action> {
        let mut out = self.release();
        self.mode = match self.mode {
            CaptureMode::Desktop => CaptureMode::Immersive,
            CaptureMode::Immersive => CaptureMode::Desktop,
        };
        if self.mode == CaptureMode::Immersive && self.allowed.keyboard_mouse && self.focused {
            self.engaged = true;
        }
        let grab = self.mode == CaptureMode::Immersive && self.forwarding();
        if grab != self.grabbed {
            self.grabbed = grab;
            out.push(Action::Grab(grab));
        }
        out
    }

    pub fn grab_failed(&mut self) {
        self.grabbed = false;
        self.mode = CaptureMode::Desktop;
    }

    pub(super) fn release(&mut self) -> Vec<Action> {
        let had = !self.keys.is_empty() || !self.buttons.is_empty();
        self.keys.clear();
        self.buttons.clear();
        if had || self.allowed.keyboard_mouse {
            vec![Action::Send(InputEvent::ReleaseAll)]
        } else {
            Vec::new()
        }
    }

    pub(super) fn shortcut(&mut self, code: KeyCode) -> Option<Vec<Action>> {
        if !self.ctrl_alt() {
            return None;
        }
        let keys = self.shortcuts;
        if code == keys.release {
            Some(self.release_forwarding())
        } else if code == keys.immersive {
            Some(self.toggle_mode())
        } else if code == keys.overlay {
            Some(vec![Action::ToggleOverlay])
        } else if code == keys.chat {
            Some(vec![Action::ToggleChat])
        } else if code == keys.mic {
            Some(vec![Action::ToggleMicMute])
        } else if code == keys.game {
            Some(vec![Action::ToggleGameMute])
        } else if code == keys.pads {
            Some(vec![Action::TogglePads])
        } else if code == keys.video {
            Some(vec![Action::ToggleVideo])
        } else if code == keys.quit {
            let mut out = self.release();
            out.push(Action::Quit);
            Some(out)
        } else {
            None
        }
    }
}

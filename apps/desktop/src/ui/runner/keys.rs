use super::*;

pub(crate) fn letter_key(letter: char) -> Option<KeyCode> {
    keycode_from_name(&letter.to_string())
}

pub(crate) fn shortcut_keys(shortcuts: &Shortcuts) -> ShortcutKeys {
    let default = ShortcutKeys::default();
    ShortcutKeys {
        immersive: letter_key(shortcuts.immersive).unwrap_or(default.immersive),
        overlay: letter_key(shortcuts.stats).unwrap_or(default.overlay),
        chat: letter_key(shortcuts.chat).unwrap_or(default.chat),
        quit: letter_key(shortcuts.leave).unwrap_or(default.quit),
        mic: letter_key(shortcuts.mic).unwrap_or(default.mic),
        game: letter_key(shortcuts.game).unwrap_or(default.game),
        pads: letter_key(shortcuts.pads).unwrap_or(default.pads),
        release: letter_key(shortcuts.release).unwrap_or(default.release),
        video: letter_key(shortcuts.video).unwrap_or(default.video),
    }
}

pub fn key_name(code: KeyCode) -> String {
    let name = format!("{code:?}");
    if let Some(letter) = name.strip_prefix("Key") {
        return letter.to_owned();
    }
    if let Some(digit) = name.strip_prefix("Digit") {
        return digit.to_owned();
    }
    name
}

pub(crate) fn is_modifier(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::ControlLeft
            | KeyCode::ControlRight
            | KeyCode::AltLeft
            | KeyCode::AltRight
            | KeyCode::ShiftLeft
            | KeyCode::ShiftRight
            | KeyCode::SuperLeft
            | KeyCode::SuperRight
    )
}

struct Redraw(crate::ui::video::Wake);

impl Notifier for Redraw {
    fn request_redraw(&self) {
        (self.0)();
    }

    fn invalidate_layout(&self) {
        (self.0)();
    }
}

pub(crate) fn redraw_shell(wake: &crate::ui::video::Wake) -> Shell {
    Shell::new(Redraw(Arc::clone(wake)))
}

pub(crate) fn make_renderer(
    gpu: &GpuContext,
    format: wgpu::TextureFormat,
    shell: &Shell,
) -> Renderer {
    let engine = Engine::new(
        &gpu.adapter,
        gpu.device.clone(),
        gpu.queue.clone(),
        format,
        None,
        shell.clone(),
    );
    Renderer::new(engine, Font::DEFAULT, Pixels(14.0))
}

pub(crate) fn make_hdr(
    gpu: &GpuContext,
    surface: Option<HdrSurface>,
) -> Option<(HdrOutput, HdrSurface)> {
    let surface = surface?;
    let output = HdrOutput::new(&gpu.device, coroom_render::hdr::HDR_FORMAT);
    output.set_scale(&gpu.queue, surface.sdr_white_scale);
    crate::ui::video::set_hdr_headroom(surface.headroom);
    tracing::info!(
        sdr_white_scale = surface.sdr_white_scale,
        headroom = surface.headroom,
        "HDR surface (Rgba16Float, ExtendedSrgbLinear)"
    );
    Some((output, surface))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewerKey {
    Step { forward: bool },
    Nothing,
    Other,
}

pub(crate) fn viewer_key(code: KeyCode, modified: bool) -> ViewerKey {
    match code {
        KeyCode::Tab => ViewerKey::Nothing,
        KeyCode::ArrowLeft if !modified => ViewerKey::Step { forward: false },
        KeyCode::ArrowRight if !modified => ViewerKey::Step { forward: true },
        _ => ViewerKey::Other,
    }
}

pub(crate) fn typing_settles(composing: bool, typing: bool, pressing: bool) -> bool {
    typing != composing && (typing || !pressing)
}

pub(crate) fn chat_focused<M, T, R: iced_core::Renderer>(
    interface: &mut UserInterface<'_, M, T, R>,
    renderer: &R,
) -> bool {
    use iced_core::widget::operation::{self, Operation, Outcome, focusable};
    let mut op = focusable::is_focused(iced_core::widget::Id::new(chat::INPUT_ID));
    interface.operate(renderer, &mut operation::black_box(&mut op));
    matches!(op.finish(), Outcome::Some(true))
}

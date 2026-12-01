#![allow(missing_docs)]

use coroom_desktop::l10n;
use coroom_desktop::ui::screens::home::{CODE_INPUT_NARROWEST, CODE_INPUT_PADDING};
use coroom_desktop::ui::shots::ShotRenderer;
use coroom_ui::tokens::text as type_size;
use iced_widget::graphics::text::cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};
use iced_widget::graphics::text::font_system;

fn width_of(text: &str, size: f32) -> f32 {
    let mut lock = font_system().write().expect("font system");
    let system = lock.raw();
    let mut buffer = Buffer::new(system, Metrics::new(size, size * 1.4));
    buffer.set_size(system, None, None);
    buffer.set_text(
        system,
        text,
        &Attrs::new().family(Family::Name(coroom_ui::font::EMBEDDED_FAMILY)),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(system, false);
    buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0, f32::max)
}

#[test]
fn the_code_placeholder_fits_the_narrowest_field() {
    if let Err(err) = ShotRenderer::new() {
        eprintln!("no placeholder width check: {err}");
        return;
    }
    let room = CODE_INPUT_NARROWEST - 2.0 * CODE_INPUT_PADDING;
    for language in ["en", "es"] {
        let bundle = l10n::bundle(language).expect("bundle");
        let text = l10n::render_with(&bundle, "home-code-placeholder", None).expect("text");
        let width = width_of(&text, type_size::BODY);
        assert!(width > 40.0, "{language}: measured {width}");
        assert!(
            width <= room,
            "{language}: “{text}” is {width:.0} px, the field has {room:.0} px"
        );
    }
    assert!(width_of("Código, p. ej. R4W 8TX", type_size::BODY) > room);
}

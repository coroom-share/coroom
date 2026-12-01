use super::*;

pub fn refresh_doctor_text(app: &mut App) {
    let text = app
        .diagnostics
        .doctor
        .as_ref()
        .map(|lines| scrub(&doctor_lines(lines).join("\n"), &private_names(app)));
    app.diagnostics.doctor_text = text;
}

pub(super) fn equipment<'a>(app: &App) -> Element<'a, Message> {
    let state = &app.diagnostics;
    let content: Element<'a, Message> = match &state.doctor_text {
        Some(text) => {
            let text = text.clone();
            container(ui::mono(text, type_size::CAPTION).wrapping(Wrapping::WordOrGlyph))
                .padding(Padding::from([gap::S, gap::M]))
                .width(Length::Fill)
                .class(ContainerClass::Code)
                .into()
        }
        None if state.doctor_pending || app.settings_page.doctor.is_loading() => {
            ui::secondary(t!("diagnostics-computer-analyzing")).into()
        }
        None => ui::secondary(t!("diagnostics-computer-without-data")).into(),
    };
    section(
        section_title(
            t!("diagnostics-computer"),
            Some(t!("diagnostics-computer-detail").to_owned()),
        ),
        content,
    )
    .into()
}

pub(super) fn guest_body<'a>(app: &App) -> Vec<Element<'a, Message>> {
    let side = &app.diagnostics.guest;
    vec![
        guest_banner(app),
        route_columns(
            tried_detail(app, &side.route),
            !side.route.candidates.is_empty(),
            guest_lines(app),
            guest_metrics(app),
        ),
        stages_card(app, side.summary.as_ref()),
        equipment(app),
    ]
}

pub(super) fn path_badge<'a>(path: Option<Path>, rtt_ms: Option<f64>) -> Element<'a, Message> {
    let (tone, text) = match (path, rtt_ms) {
        (Some(Path::Direct), Some(rtt)) => (
            Tone::Success,
            t!("diagnostics-badge-direct", rtt = stats::ms(rtt)),
        ),
        (Some(Path::Direct), None) => (
            Tone::Success,
            t!("diagnostics-badge-direct-without-rtt").to_owned(),
        ),
        (Some(Path::Relayed), Some(rtt)) => (
            Tone::Warning,
            t!("diagnostics-badge-relay", rtt = stats::ms(rtt)),
        ),
        (Some(Path::Relayed), None) => (
            Tone::Warning,
            t!("diagnostics-badge-relay-without-rtt").to_owned(),
        ),
        (None, _) => (Tone::Neutral, t!("diagnostics-badge-connecting").to_owned()),
    };
    ui::status_badge(tone, text)
}

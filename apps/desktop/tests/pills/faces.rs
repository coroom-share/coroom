use iced_widget::graphics::text::cosmic_text as ct;

const SAMPLE: &str = "SHARING";

pub fn describe_faces(family: &str) {
    let mut fonts = iced_widget::graphics::text::font_system()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let system = fonts.raw();
    for face in system.db().faces() {
        if !face
            .families
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(family))
        {
            continue;
        }
        let source = match &face.source {
            ct::fontdb::Source::Binary(_) => "embedded".to_owned(),
            ct::fontdb::Source::File(path) => path.display().to_string(),
            ct::fontdb::Source::SharedFile(path, _) => path.display().to_string(),
        };
        eprintln!(
            "{family}: face {} ({:?}) from {source}",
            face.post_script_name, face.weight
        );
    }
    let attrs = ct::Attrs::new()
        .family(ct::Family::SansSerif)
        .weight(ct::Weight::SEMIBOLD);
    let mut buffer = ct::Buffer::new(system, ct::Metrics::new(12.0, 16.0));
    buffer.set_text(system, SAMPLE, &attrs, ct::Shaping::Advanced, None);
    buffer.shape_until_scroll(system, false);
    for run in buffer.layout_runs() {
        let used: std::collections::BTreeSet<String> = run
            .glyphs
            .iter()
            .filter_map(|glyph| system.db().face(glyph.font_id))
            .map(|face| face.post_script_name.clone())
            .collect();
        eprintln!(
            "{family}: {SAMPLE:?} at 12 px with {used:?}, {:.2} px wide",
            run.line_w
        );
    }
}

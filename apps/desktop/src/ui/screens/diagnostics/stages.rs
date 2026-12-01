use super::*;

pub(super) const GROUPS: [(Stage, Stage); 5] = [
    (Stage::Captured, Stage::Encoded),
    (Stage::Encoded, Stage::Sent),
    (Stage::Sent, Stage::Received),
    (Stage::Received, Stage::Decoded),
    (Stage::Decoded, Stage::Presented),
];

pub(super) fn group_label(index: usize) -> &'static str {
    match index {
        0 => t!("diagnostics-stage-encoding"),
        1 => t!("diagnostics-stage-sending"),
        2 => t!("diagnostics-stage-network"),
        3 => t!("diagnostics-stage-decoding"),
        _ => t!("diagnostics-stage-presentation"),
    }
}

pub(super) fn groups(summary: &LatencySummary, percentile: Percentile) -> Option<[u64; 5]> {
    let mut out = [0u64; 5];
    for (slot, (from, to)) in out.iter_mut().zip(GROUPS) {
        let spans: Vec<&SpanStats> = summary
            .spans
            .iter()
            .filter(|span| span.from.index() >= from.index() && span.to.index() <= to.index())
            .collect();
        if spans.is_empty() || spans.iter().any(|span| span.samples == 0) {
            return None;
        }
        *slot = spans.iter().map(|span| percentile.of_span(span)).sum();
    }
    Some(out)
}

pub(super) fn ui_draws<'a>(app: &App) -> Element<'a, Message> {
    let text = match app.ui_draws.p50_p95() {
        Some((p50, p95)) => t!(
            "diagnostics-drawn-interface",
            percentile = app.diagnostics.percentile.label(),
            value = ms_us(match app.diagnostics.percentile {
                Percentile::P50 => p50,
                Percentile::P95 => p95,
            }),
            draws = app.ui_draws.len()
        ),
        None => t!("diagnostics-drawn-interface-empty").to_owned(),
    };
    ui::caption(text).wrapping(Wrapping::WordOrGlyph).into()
}

pub(super) fn ms_us(us: u64) -> String {
    stats::ms(us as f64 / 1000.0)
}

pub(super) fn totals(summary: &LatencySummary, percentile: Percentile) -> (String, String, String) {
    let video = (summary.total.samples > 0).then(|| percentile.of_span(&summary.total));
    let input = summary
        .input
        .as_ref()
        .filter(|input| input.samples > 0)
        .map(|input| percentile.of_input(input));
    let show = |value: Option<u64>| value.map_or_else(|| "—".to_owned(), ms_us);
    let added = video.zip(input).map(|(video, input)| video + input);
    (show(video), show(input), show(added))
}

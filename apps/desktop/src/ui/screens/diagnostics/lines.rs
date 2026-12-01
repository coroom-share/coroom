use super::*;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Line {
    pub(super) glyph: Icon,
    pub(super) tone: Option<Tone>,
    pub(super) title: String,
    pub(super) explanation: String,
    pub(super) address: Option<String>,
    pub(super) result: &'static str,
    pub(super) detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Metric {
    pub(super) label: &'static str,
    pub(super) detail: Option<String>,
    pub(super) value: String,
    pub(super) widest: Vec<String>,
    pub(super) technical: bool,
}

pub(super) fn widest(samples: &[&str]) -> Vec<String> {
    samples.iter().map(|sample| (*sample).to_owned()).collect()
}

pub(super) fn ok_line(title: String, explanation: String, result: &'static str) -> Line {
    Line {
        glyph: Icon::Check,
        tone: Some(Tone::Success),
        title,
        explanation,
        address: None,
        result,
        detail: None,
    }
}

pub(super) fn failed_line(title: String, explanation: String, result: &'static str) -> Line {
    Line {
        glyph: Icon::Close,
        tone: Some(Tone::Error),
        title,
        explanation,
        address: None,
        result,
        detail: None,
    }
}

pub(super) fn neutral_line(title: String, explanation: String, result: &'static str) -> Line {
    Line {
        glyph: Icon::CircleDashed,
        tone: None,
        title,
        explanation,
        address: None,
        result,
        detail: None,
    }
}

pub(super) fn class_title(class: CandidateClass) -> &'static str {
    match class {
        CandidateClass::Ipv6Global => t!("diagnostics-class-ipv6"),
        CandidateClass::Ipv4Public => t!("diagnostics-class-ipv4"),
        CandidateClass::CarrierNat => t!("diagnostics-class-cgnat"),
        CandidateClass::Private => t!("diagnostics-class-private"),
    }
}

pub(super) fn no_response(class: CandidateClass) -> String {
    let timeout = PUNCH_TIMEOUT.as_secs();
    match class {
        CandidateClass::Ipv6Global => t!("diagnostics-without-response-ipv6", timeout = timeout),
        CandidateClass::Ipv4Public => t!("diagnostics-without-response-ipv4", timeout = timeout),
        CandidateClass::CarrierNat => t!("diagnostics-without-response-cgnat", timeout = timeout),
        CandidateClass::Private => t!("diagnostics-without-response-private", timeout = timeout),
    }
}

pub(super) fn candidate_line(candidate: &CandidateReport) -> Line {
    let title = class_title(candidate.class).to_owned();
    let mut line = match &candidate.outcome {
        CandidateOutcome::Connected => ok_line(
            title,
            t!("diagnostics-by-here").to_owned(),
            t!("diagnostics-result-in-usage"),
        ),
        CandidateOutcome::Duplicate => ok_line(
            title,
            t!("diagnostics-duplicate").to_owned(),
            t!("diagnostics-result-answered"),
        ),
        CandidateOutcome::Failed(err) => {
            let mut line = failed_line(
                title,
                t!("diagnostics-failure-err").to_owned(),
                t!("diagnostics-result-failure"),
            );
            line.detail = Some(scrub_addresses(err.trim_end_matches('.')));
            line
        }
        CandidateOutcome::NoResponse => failed_line(
            title,
            no_response(candidate.class),
            t!("diagnostics-result-without-response"),
        ),
        CandidateOutcome::Cancelled => neutral_line(
            title,
            t!("diagnostics-cancelled").to_owned(),
            t!("diagnostics-result-not-tried"),
        ),
    };
    line.address = Some(candidate.addr.to_string());
    line
}

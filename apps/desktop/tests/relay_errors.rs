use coroom_desktop::remote::relay_text;
use coroom_session::remote::RelayProblem;

const RAW: &str = "raw-detail-for-the-log";

#[test]
fn each_relay_problem_shows_its_sentence_and_never_the_raw_text() {
    let log = coroom_desktop::logging::log_path().display().to_string();
    let cases = [
        (RelayProblem::Disabled, false),
        (RelayProblem::QuotaExceeded(RAW.into()), false),
        (RelayProblem::Unusable(RAW.into()), true),
        (RelayProblem::Stopped(RAW.into()), true),
    ];
    let mut texts = Vec::new();
    for (problem, names_the_log) in cases {
        let text = relay_text(&problem);
        assert!(!text.contains(RAW), "{problem:?}: {text}");
        assert_eq!(text.contains(&log), names_the_log, "{problem:?}: {text}");
        assert!(problem.to_string().len() > 10, "the log keeps the detail");
        texts.push(text);
    }
    texts.dedup();
    assert_eq!(texts.len(), 4, "one sentence per kind: {texts:?}");
}

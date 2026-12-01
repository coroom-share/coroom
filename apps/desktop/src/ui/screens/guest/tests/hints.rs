use super::*;

#[test]
fn the_room_title_names_the_host_when_known() {
    let mut app = watching();
    let state = app.guest.as_mut().expect("guest");
    state.host_name = None;
    assert_eq!(room_title(state), "Room");
    state.host_name = Some("Ana".into());
    let title = room_title(state);
    assert!(title.contains("Ana") && title.contains("room"), "{title}");
}

#[test]
fn every_pad_problem_has_its_own_short_text() {
    let problems = [
        PadProblem::Unreadable,
        PadProblem::NoPad,
        PadProblem::ChosenMissing,
        PadProblem::NotAPad,
        PadProblem::Choose,
        PadProblem::NoAnswer,
        PadProblem::HostFailed,
        PadProblem::HostPaused,
    ];
    let texts: Vec<String> = problems
        .into_iter()
        .map(|problem| pad_problem_short(problem, 2))
        .collect();
    assert!(texts.iter().all(|text| !text.is_empty()));
    let mut unique = texts.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), texts.len(), "{texts:?}");
    assert!(
        texts[1].contains("Player") && texts[1].contains('2'),
        "{}",
        texts[1]
    );
    assert!(texts[7].contains("paused"), "{}", texts[7]);
}

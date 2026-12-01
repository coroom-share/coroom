use super::*;

pub fn finish_session(mut session: RemoteSession) -> Ended {
    let reason = session.end_reason();
    session.close();
    Ended::new(session.summary(), reason.as_ref().map(ToString::to_string))
}

#[derive(Debug, Clone)]
pub struct Ended {
    pub summary: Option<LatencySummary>,
    pub error: Option<String>,
}

impl Ended {
    pub fn new(summary: LatencySummary, error: Option<String>) -> Self {
        let reached = summary.link.is_some()
            || summary.frames_presented > 0
            || summary.drops_total > 0
            || error.is_none();
        Self {
            summary: reached.then_some(summary),
            error,
        }
    }

    pub fn failed(error: String) -> Self {
        Self {
            summary: None,
            error: Some(error),
        }
    }
}

impl From<Result<LatencySummary, String>> for Ended {
    fn from(result: Result<LatencySummary, String>) -> Self {
        match result {
            Ok(summary) => Self {
                summary: Some(summary),
                error: None,
            },
            Err(error) => Self::failed(error),
        }
    }
}

pub const SCRIPT_READY_TIMEOUT: Duration = Duration::from_secs(20);

pub fn play_script(input: &GuestInput, script: &InputScript) -> Result<ScriptReport, String> {
    let deadline = Instant::now() + SCRIPT_READY_TIMEOUT;
    while !input.ready() {
        if Instant::now() >= deadline {
            return Err(format!(
                "the input was not ready in {} s (is there a pairwise key?)",
                SCRIPT_READY_TIMEOUT.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(10));
    }
    script.play(input).map_err(|err| err.to_string())
}

pub fn run_join_headless(
    identity: Identity,
    options: &JoinOptions,
    json: bool,
    until_stopped: impl FnOnce(&RemoteSession),
) -> Ended {
    let script = match options
        .input_script
        .as_deref()
        .map(InputScript::from_file)
        .transpose()
    {
        Ok(script) => script,
        Err(err) => return Ended::failed(err.to_string()),
    };
    let sink = Box::new(PresenterSink::new(NullPresenter::new()));
    let session = match start_guest(identity, options, sink, DecodeOutput::Gpu { vulkan: None }) {
        Ok(session) => session,
        Err(err) => return Ended::failed(err.to_string()),
    };
    let printer = print_events(&session, json);
    let player = script.map(|script| {
        let input = session.input();
        thread::spawn(move || {
            let result = play_script(&input, &script);
            match &result {
                Ok(report) => eprintln!(
                    "Input script: {} events in {:.2} s.",
                    report.events,
                    report.elapsed.as_secs_f64()
                ),
                Err(err) => eprintln!("error: input script: {err}"),
            }
            result
        })
    });
    if options.frames.is_some() {
        while !session.wait(Duration::from_millis(250)) {}
    } else if let Some(player) = player {
        let played = player.join();
        thread::sleep(Duration::from_millis(500));
        if let Ok(Err(err)) = played {
            let _ = finish_session(session);
            let _ = printer.join();
            return Ended::failed(format!("input script: {err}"));
        }
    } else {
        until_stopped(&session);
    }
    let finished = finish_session(session);
    let _ = printer.join();
    finished
}

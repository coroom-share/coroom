use std::fmt::Display;

use coroom_session::SessionError;

use super::Event;

pub(super) fn failed(err: impl Display) -> Event {
    tracing::warn!(error = %err, "action failed");
    Event::Failed(t!("error-unknown", path = log_path()))
}

pub(super) fn session_failed(err: &SessionError) -> Event {
    tracing::warn!(error = %err, "room action failed");
    Event::Failed(crate::remote::session_text(err))
}

pub(super) fn log_path() -> String {
    crate::logging::log_path().display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "raw-detail-for-the-log";

    fn shown(event: Event) -> String {
        match event {
            Event::Failed(text) => text,
            other => unreachable!("{other:?}"),
        }
    }

    #[test]
    fn raw_errors_become_a_sentence_with_the_log_path() {
        let text = shown(failed(RAW));
        assert_eq!(text, t!("error-unknown", path = log_path()));
        assert!(!text.contains(RAW));
    }

    #[test]
    fn session_errors_show_their_kind() {
        let text = shown(session_failed(&SessionError::Network(RAW.into())));
        assert_eq!(text, t!("error-server-unreachable"));
        let text = shown(session_failed(&SessionError::HostOnly));
        assert_eq!(text, t!("error-unknown", path = log_path()));
    }
}

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayProblem {
    Disabled,
    QuotaExceeded(String),
    Unusable(String),
    Stopped(String),
}

impl fmt::Display for RelayProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelayProblem::Disabled => {
                f.write_str("the server has no relay: the room only works directly")
            }
            RelayProblem::QuotaExceeded(message) => f.write_str(message),
            RelayProblem::Unusable(err) => write!(f, "could not use the relay: {err}"),
            RelayProblem::Stopped(code) => {
                write!(f, "the relay stopped forwarding the room ({code})")
            }
        }
    }
}

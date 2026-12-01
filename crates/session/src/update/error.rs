use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    Network(String),
    Damaged(String),
    Disk(String),
    Install(String),
    Other(String),
}

impl UpdateError {
    pub fn detail(&self) -> &str {
        match self {
            UpdateError::Network(what)
            | UpdateError::Damaged(what)
            | UpdateError::Disk(what)
            | UpdateError::Install(what)
            | UpdateError::Other(what) => what,
        }
    }
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.detail())
    }
}

impl std::error::Error for UpdateError {}

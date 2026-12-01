use serde::Serialize;

mod account;
mod room;
mod update;
mod warning;

pub use account::{account, friend, friend_change};
pub use room::{audio, chat, pad_note, relay, session};
pub use update::update_text;
pub use warning::warning;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sentence {
    pub id: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<Arg>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Arg {
    Text(String),
    Number(u64),
    Sentence(Sentence),
}

impl Sentence {
    pub fn new(id: &'static str) -> Self {
        Sentence {
            id,
            args: Vec::new(),
        }
    }

    pub fn with(mut self, arg: impl Into<Arg>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn logged(id: &'static str) -> Self {
        Sentence::new(id).with(log_place())
    }
}

fn log_place() -> Sentence {
    Sentence::new("error_log_place")
        .with(Sentence::new("settings_title"))
        .with(Sentence::new("settings_log"))
}

impl From<String> for Arg {
    fn from(text: String) -> Self {
        Arg::Text(text)
    }
}

impl From<&str> for Arg {
    fn from(text: &str) -> Self {
        Arg::Text(text.to_owned())
    }
}

impl From<u64> for Arg {
    fn from(number: u64) -> Self {
        Arg::Number(number)
    }
}

impl From<Sentence> for Arg {
    fn from(sentence: Sentence) -> Self {
        Arg::Sentence(sentence)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub sentence: Sentence,
    pub detail: String,
}

impl Failure {
    pub fn new(sentence: Sentence, detail: impl Into<String>) -> Self {
        Failure {
            sentence,
            detail: detail.into(),
        }
    }

    pub fn unknown(detail: impl Into<String>) -> Self {
        Failure::new(Sentence::logged("error_unknown"), detail)
    }
}

impl From<String> for Failure {
    fn from(detail: String) -> Self {
        Failure::unknown(detail)
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.detail, self.sentence.id)
    }
}

#[cfg(test)]
mod tests;

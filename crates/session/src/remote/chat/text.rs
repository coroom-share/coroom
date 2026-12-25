use coroom_transport::proto::control::{CHAT_TEXT_MAX_BYTES, CHAT_TEXT_MAX_CHARS};

use super::ChatError;

pub fn validate_text(text: &str) -> Result<String, ChatError> {
    let text = validate_caption(text)?;
    if text.is_empty() {
        return Err(ChatError::Empty);
    }
    Ok(text)
}

pub fn validate_caption(text: &str) -> Result<String, ChatError> {
    if text.len() > CHAT_TEXT_MAX_BYTES * 2 {
        return Err(ChatError::TooLong {
            chars: text.chars().count(),
        });
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim();
    let chars = text.chars().count();
    if chars > CHAT_TEXT_MAX_CHARS || text.len() > CHAT_TEXT_MAX_BYTES {
        return Err(ChatError::TooLong { chars });
    }
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(ChatError::ControlCharacters);
    }
    Ok(text.to_owned())
}

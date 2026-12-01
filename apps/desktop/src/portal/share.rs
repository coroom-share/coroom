use coroom_session::capture::{RestoreTokenSink, ShareKind};

use super::RestoreTokens;

#[cfg(target_os = "linux")]
pub fn load_restore_tokens() -> RestoreTokens {
    RestoreTokens::load(&super::restore_tokens_path())
}

#[cfg(not(target_os = "linux"))]
pub fn load_restore_tokens() -> RestoreTokens {
    RestoreTokens::default()
}

#[cfg(target_os = "linux")]
pub fn saved_restore_token(kind: ShareKind) -> Option<String> {
    load_restore_tokens().get(kind).map(str::to_owned)
}

#[cfg(not(target_os = "linux"))]
pub fn saved_restore_token(_kind: ShareKind) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
pub fn remember_restore_token(kind: ShareKind, token: Option<String>) {
    let mut tokens = load_restore_tokens();
    tokens.set(kind, token);
    if let Err(err) = tokens.save(&super::restore_tokens_path()) {
        tracing::warn!(error = %err, "could not save the portal permission");
    }
}

#[cfg(not(target_os = "linux"))]
pub fn remember_restore_token(_kind: ShareKind, _token: Option<String>) {}

#[cfg(target_os = "linux")]
pub fn restore_token_sink(kind: ShareKind) -> Option<RestoreTokenSink> {
    Some(Box::new(move |token| remember_restore_token(kind, token)))
}

#[cfg(not(target_os = "linux"))]
pub fn restore_token_sink(_kind: ShareKind) -> Option<RestoreTokenSink> {
    None
}

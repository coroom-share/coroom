use super::*;

pub fn normalize_url(input: &str) -> Result<String, String> {
    let text = input.trim().trim_end_matches('/');
    if text.is_empty() {
        return Err(t!("login-enter-address-server").to_owned());
    }
    let url = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    if !url.starts_with("https://") {
        return Err(t!("login-https-only").to_owned());
    }
    if let Err(err) = crate::account::server_host(&url) {
        tracing::debug!(error = %err, "server address");
        return Err(t!("login-address-not-valid").to_owned());
    }
    Ok(url)
}

pub fn grouped_fingerprint(fingerprint: &str) -> String {
    fingerprint
        .chars()
        .filter(char::is_ascii_hexdigit)
        .collect::<String>()
        .to_ascii_uppercase()
        .as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn validate(state: &State) -> FieldErrors {
    let mut errors = FieldErrors::default();
    let username = state.username.trim();
    if username.is_empty() {
        errors.username = Some(t!("login-enter-your-name-user").to_owned());
    } else if state.invitation
        && !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        errors.username = Some(t!("login-only-letters-without-check-digits-and").to_owned());
    }
    if state.device.trim().is_empty() {
        errors.device = Some(t!("login-name-it-name-a-this-computer-by").to_owned());
    }
    if state.invitation {
        if state.code.trim().is_empty() {
            errors.code = Some(t!("login-enter-code-invitation").to_owned());
        }
        if state.password.chars().count() < 12 {
            errors.password = Some(t!("login-password-new-needs-less").to_owned());
        } else if state.password != state.password2 {
            errors.password2 = Some(t!("login-passwords-not-match").to_owned());
        }
    } else if state.password.is_empty() {
        errors.password = Some(t!("login-enter-your-password").to_owned());
    }
    errors
}

pub fn silent_seconds(state: &State, now: Instant) -> Option<u64> {
    let seconds = now.duration_since(state.waiting_since).as_secs();
    ((state.busy || state.restoring) && seconds >= 3).then_some(seconds)
}

pub fn fingerprint_lines(fingerprint: &str) -> Vec<String> {
    grouped_fingerprint(fingerprint)
        .split(' ')
        .collect::<Vec<_>>()
        .chunks(8)
        .map(|groups| groups.join(" "))
        .collect()
}

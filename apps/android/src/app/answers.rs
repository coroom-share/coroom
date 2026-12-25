use super::*;

pub(super) fn signed_in(signed: &SignedIn) -> Value {
    json!({
        "server": signed.credentials.server,
        "username": signed.credentials.username,
        "display_name": signed.credentials.display_name,
        "user_id": signed.credentials.user_id,
        "avatar": signed.avatar,
        "fingerprint": signed.fingerprint,
    })
}

pub(super) fn answer(method: &str, result: Result<Value, Failure>) -> String {
    let value = match result {
        Ok(ok) => json!({ "ok": ok }),
        Err(failure) if failure.detail == NOT_SIGNED_IN => {
            json!({ "error": failure.sentence, "code": NOT_SIGNED_IN_CODE })
        }
        Err(failure) if failure.detail == images::UNDECODED => {
            json!({ "error": failure.sentence, "code": images::UNDECODED_CODE })
        }
        Err(failure) => {
            tracing::warn!(method, error = %failure, "operation failed");
            json!({ "error": failure.sentence })
        }
    };
    value.to_string()
}

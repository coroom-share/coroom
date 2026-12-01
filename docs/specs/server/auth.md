# coroom-server: auth, auth::password, auth::token, auth::names, auth::state

## auth
Authentication: Argon2id passwords, opaque session tokens, device challenges, invitation codes and attempt limits.

| Constant | Value |
|---|---|
| `SESSION_TTL` | 30 days (device session token). |
| `WEB_SESSION_TTL` | 12 h (web admin UI token). |
| `CHALLENGE_TTL` | 60 s (device challenge). |
| `INVITATION_TTL_HOURS` / `INVITATION_MAX_HOURS` | 72 default / 720 max. |
| `MAX_FAILURES` / `FAILURE_WINDOW` | 5 login failures per minute, per account and per IP. |
| `MAX_FRIEND_REQUESTS` | 10 per minute per account. |
| `MAX_AVATAR_CHANGES` | 10 per minute per account (upload or remove). |

- Passwords: Argon2id with OWASP parameters (m = 19 MiB, t = 2, p = 1), PHC format, computed in `spawn_blocking`. Minimum `MIN_PASSWORD_LEN` characters. A user that does not exist is checked against a dummy hash so the response takes the same time.
- Tokens: 32 random bytes in hex; the database stores only their SHA-256.
- Device challenges: 32 random bytes valid `CHALLENGE_TTL`; the client signs `COROOM_PUBLIC_HOST || challenge` with the identity whose public key it presented.
- Attempt limit: after `MAX_FAILURES` failures, the same answer for everything (also for the right password) until the minute passes.
- Actions that notify others (friend requests, avatar changes): a cap per account and minute, so nobody can flood another's signaling queue with notifications.

## auth::password
- `hash_password`: PHC hash (slow: call from `spawn_blocking`); error text `could not hash the password: {err}`.
- `verify_password(password, phc)`: slow; `false` on a malformed PHC string.
- `dummy_verify`: as slow as `verify_password` and always false, for unknown users (dummy hash of a random seed, computed once).
- `validate_password`: errors `the password must have at least {MIN} characters` / `the password cannot have more than {MAX} characters`.

## auth::token
- `random_bytes::<N>()` (system RNG, `None` on failure), `sha256`.
- `new_token()`: client text and its hash for the database. `token_hash(token)`: SHA-256 of the trimmed token.
- `constant_time_eq`: constant-time comparison (dev token).
- `new_invitation_code`: `XXXX-XXXX-XXXX`, 60 bits from the room-code alphabet without ambiguous characters.
- `normalize_invitation_code`: drops dashes/spaces, uppercases. `invitation_hash`: SHA-256 of the normalized code.

## auth::names
- `validate_username`: 3-32 chars, ASCII letters/digits, `.`, `-`, `_`; trimmed. Errors `the username must have between 3 and 32 characters`, `the username only allows letters, digits, "." , "-" and "_"`.
- `validate_display_name`: 1-64 chars, no control characters. Errors `the display name must have between 1 and 64 characters`, `the display name cannot contain control characters`.
- `clean_device_name`: 1-64 chars without control characters; default `device`.

## auth::state
- `PendingChallenge`: user who passed the password, presented public key, device name, the 32 challenge bytes, private expiry.
- `AuthState`: in-memory pending challenges (at most 4096, memory protection) and attempt/action limits. A poisoned lock counts as limited / not allowed.
- `limited(username, ip)` / `failed(username, ip)`: per account (lowercased) and IP (canonical) failures.
- `limited_ip` / `failed_ip`: IP only (invitation redemption).
- `allow(action, user)`: records the action and says whether it fits its cap for the last minute; a refused one does not count.
- `issue_challenge` returns id and bytes; `take_challenge` removes it (single use), `None` if missing or expired.
- `Action::FriendRequest` (`POST /friends/requests`), `Action::AvatarChange` (`PUT`/`DELETE /me/avatar`).

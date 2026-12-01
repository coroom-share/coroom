# coroom-server: api, api::reply, api::session, api::login, api::me, api::avatar, api::friends

## api

API `/api/v1`: first administrator, login with device challenge, session, invitations, friends, avatars and relay usage. Admin routes live in `crate::admin`.

Uniform errors `{ "error", "message" }` (messages in English); `Authorization: Bearer <token>`. No log line includes tokens, passwords or keys.

`handle(state, request, rest)` routes:

| Method | Path | Handler |
|---|---|---|
| GET | `/setup` | setup status |
| POST | `/setup` | create first administrator |
| POST | `/auth/login` | password login (+ device challenge) |
| POST | `/auth/login/complete` | signed challenge -> session |
| POST | `/auth/logout` | delete current session |
| GET | `/me` | user, device, expiry |
| GET | `/me/devices` | devices of the account |
| DELETE | `/me/devices/{id}` | unlink a device |
| PUT / DELETE | `/me/avatar` | set / remove own avatar |
| GET | `/users/{id}/avatar` | avatar PNG |
| POST | `/invitations/redeem` | create an account with an invitation code |
| GET | `/friends` | friends, incoming and outgoing requests |
| POST | `/friends`, `/friends/requests` | send (or accept reciprocal) friend request |
| POST | `/friends/requests/{id}/accept` | accept |
| DELETE | `/friends/requests/{id}` | decline / cancel |
| DELETE | `/friends/{id}` | remove friend |
| GET | `/usage` | relay usage this month |
| any | `/admin/...` | `crate::admin::handle` |

## api::reply

- `Handled = Result<Response, Response>`: a handler's result, the good response or the error one.
- `ok`, `created`, `empty` (`{}` with 200): JSON responses. `fail(status, code, message)`, `bad_request`, `not_found(code, message)`.
- `internal(err)`: logs the error, answers 500 `internal`.
- `db_error`: `Conflict` -> 409 `conflict`, `NotFound` -> 404 `not_found`, else internal.
- `too_many()`: 429 `too_many_attempts` (failed login/redeem attempts). `slow_down()`: 429 `too_many_requests` (an `auth::Action` budget is exhausted). `invalid_credentials()`: 401.
- `body(request)`: deserializes the JSON body (400 on error). `id(segment)`: positive `i64` path identifier (400 otherwise). `as_u64`: non-negative id to `u64` (0 for negatives).

## api::session

- `session(state, request)`: the session of the `Authorization: Bearer` token; 401 `unauthorized` if missing/expired, 403 `disabled` if the account is disabled.
- `user_dto`, `device_dto` (fingerprint = SHA-256 of the device public key), `friend_dto` (online/activity only when `presence`).
- `hash(password)` / `verify(password, phc)`: Argon2 on a blocking thread; `verify` with no user runs a dummy verification to keep timing uniform.
- `validate_new_user(username, display_name, password)`: validated username and display name (defaults to the username) and password policy.

## api::login

- `setup_status`: `{ needed, server_host, version }`.
- `setup`: creates the first administrator; 409 `already_setup` once one exists (also if a concurrent setup won).
- `login`: rate-limited per username+IP. Bad password or disabled user -> 401 `invalid_credentials` (counts as failure). Without `public_key`: only administrators get a web session (`WEB_SESSION_TTL`), others get 403 `device_required`. With an Ed25519 hex `public_key`: issues a challenge (`CHALLENGE_TTL`) bound to user, key and cleaned device name.
- `login_complete`: takes the challenge once (401 `challenge_expired`), verifies the Ed25519 signature over `challenge_message(public_host, challenge)` (401 `invalid_signature`), upserts the device (logs if it moved from another account) and issues a session (`SESSION_TTL`).
- `logout`: deletes the current session.

## api::me

- `me`, `devices` (with `current`), `delete_device` (404 `device_not_found` if not on the account).
- `redeem`: 403 `invitations_disabled` when `COROOM_REGISTRATION=admin`; failed codes count as attempts of the IP (429 `too_many_attempts`); 404 `invalid_invitation`; 409 `username_taken`.
- `usage`: per-day relay bytes of the current month, merging the database with quota bytes not yet flushed.

## api::avatar

- `AVATAR_HEADERS`: like the API headers, but the avatar may be stored in the client's private cache if it revalidates with the `ETag` (the path does not change with the version): `cache-control: private, no-cache`, nosniff, `default-src 'none'; frame-ancestors 'none'`, DENY, no-referrer, HSTS.
- `avatar_etag(version)`: `"<14 hex digits>"`.
- `PUT /me/avatar`: the body is the PNG; the server validates, re-encodes and stores it; responds with the user and its new avatar version. Rate-limited by `Action::AvatarChange`. 413 `too_large`, 400 `invalid_avatar`. Same image as now: nothing stored or announced.
- `DELETE /me/avatar`: removes it and notifies the hub if there was one.
- `GET /users/{id}/avatar`: visible to any user with a session on this server (friends already see names, and a room shows people who are not friends of each other). With `If-None-Match` equal to the `ETag` (weak or `*` accepted): `304` with no body. 404 `no_avatar`.

## api::friends

- `friends`: friends with presence, incoming and outgoing requests (without presence).
- `add_friend`: rate-limited by `Action::FriendRequest`; 404 `user_not_found`; 400 for oneself. Only a new request notifies the other user: repeating it does not ring again. Returns `accepted` when the other had already asked or they were already friends.
- `accept_friend`, `decline_friend` (404 `not_found`), `remove_friend` (404 `not_friends`).

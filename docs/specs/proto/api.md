# coroom-proto: api, api::account, api::friends, api::admin

## api

JSON types of the server HTTP API, shared by `coroom-server` and the client
(`coroom_transport::api`).

- All routes hang from `API_PREFIX = "/api/v1"`, over HTTP/3 or HTTP/2 over TLS on TCP.
- Errors are `{ "error": "code", "message": "text to display" }` (`ApiError`).
- Authentication: `Authorization: Bearer <token>`.
- Public keys, signatures and challenges are hex (`crate::hex`); dates are Unix seconds (UTC).

| Constant | Value | Meaning |
|---|---|---|
| `API_PREFIX` | `/api/v1` | prefix of every route |
| `MIN_PASSWORD_LEN` | 12 | minimum password length |
| `MAX_PASSWORD_LEN` | 256 | maximum password length (Argon2 accepts more, pointless) |
| `AVATAR_SIDE_MAX` | 256 | max avatar side in px (avatars are square) |
| `AVATAR_SIDE_MIN` | 16 | min avatar side in px |
| `AVATAR_MAX_BYTES` | 320 KiB | max PNG size for `PUT /me/avatar`; an uncompressed RGBA PNG of `AVATAR_SIDE_MAX`² is ~257 KiB, so any allowed image fits |
| `AVATAR_CONTENT_TYPE` | `image/png` | avatar content type |

Functions:

- `avatar_version(&[u8; 32]) -> u64`: top 53 bits of the SHA-256 of the stored PNG (53 so it is an
  exact JSON number). Changes with the image; used as cache key and `ETag`.
- `avatar_path(user) -> String`: `/users/{user}/avatar` (under `API_PREFIX`).
- `challenge_message(server_host, challenge) -> Vec<u8>`: what the device signs to complete login:
  `server_host || challenge`.

### api (root): `ApiError`

Body of every error response: `error` (stable code: `invalid_credentials`, `not_found`, ...) and
`message` (text to display).

## api::account

Re-exported from `api`.

| Type | Endpoint / use | Fields |
|---|---|---|
| `SetupStatus` | `GET /setup`: whether the first admin is still missing | `needed` (true until an admin exists), `server_host` (public name), `version` |
| `SetupRequest` | `POST /setup`: create the first admin (only if none) | `username` (3-32 chars: letters, digits, `.`, `-`, `_`), `password` (>= `MIN_PASSWORD_LEN`), `display_name?` (defaults to username) |
| `User` | user as seen by itself or by the admin | `id`, `username` (unique, case-insensitive), `display_name`, `is_admin`, `avatar?` (`avatar_version`, `None` = no avatar) |
| `LoginRequest` | `POST /auth/login` | `username`, `password`, `public_key?` (device Ed25519 key, hex), `device_name?` |
| `LoginChallenge` | device challenge; client returns `Identity::sign(server_host || challenge)` | `challenge_id`, `challenge` (32 random bytes hex), `server_host` (`COROOM_PUBLIC_HOST`, prepended in the signed data), `expires_in` (seconds left, 60) |
| `LoginComplete` | `POST /auth/login/complete` | `challenge_id`, `signature` (Ed25519, hex) |
| `SessionToken` | opaque session token (32 bytes hex) | `token` (for `Authorization: Bearer`), `expires_at`, `user` |
| `Device` | linked device | `id`, `name`, `fingerprint` (SHA-256 of its public key), `created_at`, `last_seen_at` |
| `Devices` | `GET /me/devices` | `current` (device of this request's session; `None` from the web UI), `devices` (most recently used first) |
| `Me` | `GET /me` | `user`, `device` (`None` in web UI), `expires_at` |
| `RedeemRequest` | `POST /invitations/redeem`: create account with invitation code | `code` (`XXXX-XXXX-XXXX`), `username`, `password`, `display_name?` |

Login flow: with `public_key` (the device's Ed25519 identity) the server answers with a
`LoginChallenge` the device signs in `POST /auth/login/complete`; without it (admins only) it
answers with a `SessionToken` for the web UI (`/admin`) that opens neither signalling nor relay.

Optional fields (`?`) are `#[serde(default, skip_serializing_if = "Option::is_none")]`: they may be
absent in JSON and are omitted when `None`.

## api::friends

Re-exported from `api`.

| Type | Endpoint / use | Fields |
|---|---|---|
| `Friend` | a friend (or someone requesting) | `id`, `username`, `display_name`, `online` (connected to signalling; friends only, `false` in requests), `activity` (`signal::Activity`, friends online only; omitted when `Idle`), `avatar?` |
| `FriendRequest` | pending friend request | `id`, `user` (the other user: sender or recipient), `created_at` |
| `Friends` | `GET /friends` | `friends`, `incoming`, `outgoing` |
| `AddFriend` | `POST /friends/requests` (alias `POST /friends`) | `username` |
| `AddFriendResult` | result of a request: if the other had already asked, it is accepted | `accepted` (true if already friends), `user` |
| `DayUsage` | relay bytes of one day | `day` (`YYYY-MM-DD` UTC), `bytes` (relayed in the user's rooms) |
| `Usage` | `GET /usage`: own relay usage this month | `month` (`YYYY-MM` UTC), `bytes`, `quota_bytes` (`None` = unlimited), `relay_enabled`, `days` |

## api::admin

Re-exported from `api`.

| Type | Endpoint / use | Fields |
|---|---|---|
| `AdminUser` | user in administration | `id`, `username`, `display_name`, `is_admin`, `disabled` (cannot log in; sessions closed), `created_at`, `devices` (count), `last_seen_at?`, `online`, `avatar` (`#[serde(default)]`; admin can remove it) |
| `CreateUser` | `POST /admin/users` | `username`, `password`, `display_name?`, `is_admin` (default false) |
| `UpdateUser` | `PATCH /admin/users/{id}` | `display_name?`, `is_admin?`, `disabled?` |
| `SetPassword` | `POST /admin/users/{id}/password` | `password` |
| `Invitation` | invitation code (without the code: shown only on creation) | `id`, `hint` (last chars of the code), `note` (who it is for), `created_at`, `expires_at`, `state` (`pending`, `used`, `expired`, `revoked`), `used_by?` |
| `CreateInvitation` | `POST /admin/invitations` | `note` (default empty), `hours?` (validity, default 72, max 720) |
| `CreatedInvitation` | response of `POST /admin/invitations` | `code` (`XXXX-XXXX-XXXX`, never shown again), `invitation` |
| `UserUsage` | relay usage of one user in a month | `user_id`, `username`, `bytes` |
| `AdminUsage` | `GET /admin/usage[?month=YYYY-MM]` | `month`, `quota_bytes` (per user, `None` = unlimited), `total`, `users` (most to least) |
| `RoomInfo` | active room, not identified (no code, no members) | `guests`, `relayed`, `relay_bytes`, `relay_dropped` (datagrams dropped for exceeding `COROOM_RELAY_MAX_KBPS`) |
| `Rooms` | `GET /admin/rooms` | `rooms` |
| `Settings` | `GET /admin/settings`, read-only | see below |

`Settings` fields: `version`, `protocol`, `source_url` (`COROOM_SOURCE_URL`: the AGPL requires
offering the source to network users), `public_host` (`COROOM_PUBLIC_HOST`), `public_udp_port`,
`public_tcp_port`, `tls_mode` (`self-signed` or `files`), `certificate_fingerprint` (SHA-256),
`certificate_not_after?` (RFC 3339), `registration` (`admin` or `invite`), `relay_enabled`,
`relay_quota_gb_per_month` (0 = unlimited), `relay_max_kbps` (per room, 0 = unlimited),
`max_guests_per_room`, `udp_reachable?` (UDP self-check result), `udp_checked_at?` (RFC 3339),
`dev_mode` (`COROOM_DEV_TOKEN` set). `Settings` is `PartialEq` but not `Eq` (has an `f64`).

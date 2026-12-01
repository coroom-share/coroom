# coroom-server: db, db::error, db::rows, db::users, db::avatars, db::devices, db::sessions, db::invitations, db::friends, db::usage

## db
SQLite database of the server: pool, migrations and repositories.
- `sqlx` with runtime queries (no macros that need `DATABASE_URL`), `WAL` journal, `synchronous = NORMAL`, foreign keys on, busy timeout 5 s, pool of 8 connections.
- File `COROOM_DATA_DIR/coroom.db` (`DATABASE_FILE = "coroom.db"`); `Db::open` creates the parent directory if missing.
- Migrations of `apps/server/migrations/` are embedded in the binary (`include_str!`, `MIGRATIONS` in order: 1 `accounts`, 2 `avatars`) and applied with the `sqlx` `Migrator`, which records applied ones in `_sqlx_migrations`: starting twice repeats nothing. The SQL files must never change (their checksums are stored in existing databases).
- Backups use `VACUUM INTO`, SQLite's online consistent copy (valid while the server runs).
- `sql(text)`: wraps query text built in code only (never user data: that always goes through `bind`) as `AssertSqlSafe`.
- `as_u64`: negative values read as 0.

| Item | Description |
|---|---|
| `Db` | Database handle; cheap to clone (shares the pool). |
| `Db::open(path)` | Opens or creates the database and applies migrations. |
| `Db::migrate()` | Applies pending migrations (idempotent). |
| `Db::backup(path)` | Online consistent copy into `path`; `path` must not exist (`Conflict("backup file already exists")`). |
| `Db::close()` | Closes the pool. |

## db::error
| Item | Description |
|---|---|
| `DbError::Conflict(&str)` | Already exists (username, device key...). Display `already exists: {what}`. |
| `DbError::NotFound(&str)` | Does not exist or cannot be used. Display `not found: {what}`. |
| `DbError::Sqlx` | SQLite error. Display `database error: {err}`. |
| `DbError::Migrate` | Migration error. Display `migration error: {err}`. |
| `From<sqlx::Error>` | Unique-constraint violations map to `Conflict("duplicate record")`. |
| `username_taken` (private) | Maps a unique violation on user insert to `Conflict("username")`. |
| `DbResult<T>` | `Result<T, DbError>`. |

## db::rows
| Type | Fields / meaning |
|---|---|
| `UserRow` | id, username, display name, Argon2id PHC hash, admin flag, disabled flag, creation time, avatar version (`None`: no avatar). |
| `AdminUserRow` | user plus number of linked devices and last time any device was used (admin listing). |
| `DeviceRow` | id, owner user, Ed25519 public key (32 bytes), name, creation time, last use. A stored key that is not 32 bytes is a decode error ("corrupt device public key"). |
| `SessionRow` | valid session with its user and device (`None` = web admin UI), expiry. |
| `InvitationRow` | id, last characters of the code (`hint`), note, created, expires, used at, used by (username), revoked at. `state(now)`: `used`, `revoked`, `expired` or `pending` (in that priority). |
| `FriendRequestRow` | id, sender, recipient, the other user (from the asker's point of view), date. |
| `FriendOutcome` | `Requested` (sent now), `AlreadyRequested` (pending), `Accepted` (the other had already asked: now friends), `AlreadyFriends`. |

## db::users
- `count_users`, `has_admin` (at least one admin), `count_active_admins` (enabled admins).
- `create_first_admin`: creates the first admin only if there is none, atomically (`INSERT ... WHERE NOT EXISTS`); `None` if one already existed.
- `create_user`: `Conflict("username")` if taken; usernames are compared case-insensitively (schema collation).
- `user_by_name` (case-insensitive), `user_by_id`, `list_users` (with device count and last use, ordered by username NOCASE).
- `update_user`: changes display name, admin role or disabled state (each optional); `NotFound("user")`.
- `delete_user`: deletes the user and everything theirs by cascade (devices, sessions, friendships, requests, avatar, relay usage); invitations they created or used stay with no author. `false` if it did not exist.
- `set_password`: new hash and closes every session of the user, in one transaction.

## db::avatars
- `set_avatar(user, png, version)`: stores the already validated PNG with its version, replacing any previous one; version > i64::MAX gives `NotFound("avatar version")`; unknown user `NotFound("user")`.
- `delete_avatar`: `false` if the user had none.
- `avatar(user)`: version and PNG; `None` if no avatar, no such user or the user is disabled.

## db::devices
- `upsert_device(user, key, name)`: links the key to the user, or updates its name and last use if already linked. If another account held the key, it moves to this one: the device signed out of that account and into this one, and only whoever has the device has the key. The other account loses the device and its sessions on it (`ON DELETE CASCADE`); its account and everything else stay. Returns that other account's id too.
- `devices(user)`: most recently used first.
- `delete_device(user, device)`: unlinks; its session goes by cascade (the key no longer opens signaling or the relay). `false` if not that user's.
- `touch_device`: records use.

## db::sessions
- `create_session(token_hash, user, device, expires)`: with a device, replaces its existing session (one per device).
- `session(token_hash)`: valid (unexpired) session with user and device.
- `delete_session`, `delete_user_sessions`, `purge_expired` (returns rows removed; run hourly by the server).

## db::invitations
- `create_invitation(code_hash, hint, note, created_by, expires)`.
- `list_invitations`: newest first, with the redeemer's username.
- `revoke_invitation`: only unused, unrevoked ones; `false` otherwise.
- `redeem_invitation`: consumes a valid invitation and creates the user, all or nothing; an invalid/used/expired/revoked code is `NotFound("invitation")`; a taken username is `Conflict("username")` and does not spend the invitation.

## db::friends
- Friendships are stored once per pair with `user_a < user_b` (`pair`).
- `are_friends`, `friends(user)` (ordered by username NOCASE), `friend_ids`.
- `friend_requests(user, incoming)`: received or sent requests.
- `request_friend(from, to)`: if `to` had already asked `from`, they become friends (`Accepted`); asking each other at the same time is accepting.
- `accept_friend(request, user)`: returns the sender; `NotFound("friend request")`.
- `delete_friend_request`: decline (recipient) or withdraw (sender).
- `remove_friend`: stop being friends.
- `befriend` (private): removes requests in both directions and inserts the friendship.

## db::usage
Relay usage accounting per user and day (days since 1970).
- `add_usage(user, day, bytes)`: adds (saturating at i64::MAX).
- `usage_days(user, first, last)`: bytes per day, inclusive range.
- `usage_sum(user, first, last)`, `usage_by_user(first, last)` (most first, then username), `usage_total_day(day)`.

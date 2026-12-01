use sqlx::Row;
use sqlx::sqlite::SqliteRow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRow {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub is_admin: bool,
    pub disabled: bool,
    pub created_at: i64,
    pub avatar: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUserRow {
    pub user: UserRow,
    pub devices: i64,
    pub last_seen_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub id: i64,
    pub user_id: i64,
    pub public_key: [u8; 32],
    pub name: String,
    pub created_at: i64,
    pub last_seen_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: i64,
    pub user: UserRow,
    pub device: Option<DeviceRow>,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitationRow {
    pub id: i64,
    pub hint: String,
    pub note: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub used_at: Option<i64>,
    pub used_by: Option<String>,
    pub revoked_at: Option<i64>,
}

impl InvitationRow {
    pub fn state(&self, now: i64) -> &'static str {
        if self.used_at.is_some() {
            "used"
        } else if self.revoked_at.is_some() {
            "revoked"
        } else if self.expires_at <= now {
            "expired"
        } else {
            "pending"
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendRequestRow {
    pub id: i64,
    pub from_user: i64,
    pub to_user: i64,
    pub other: UserRow,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendOutcome {
    Requested,
    AlreadyRequested,
    Accepted,
    AlreadyFriends,
}

pub(super) const USER_COLUMNS: &str = "u.id, u.username, u.display_name, u.password_hash, \
                                       u.is_admin, u.disabled, u.created_at, u.avatar_version";

pub(super) fn user_from(row: &SqliteRow) -> Result<UserRow, sqlx::Error> {
    Ok(UserRow {
        id: row.try_get("id")?,
        username: row.try_get("username")?,
        display_name: row.try_get("display_name")?,
        password_hash: row.try_get("password_hash")?,
        is_admin: row.try_get::<i64, _>("is_admin")? != 0,
        disabled: row.try_get::<i64, _>("disabled")? != 0,
        created_at: row.try_get("created_at")?,
        avatar: row
            .try_get::<Option<i64>, _>("avatar_version")?
            .and_then(|version| u64::try_from(version).ok()),
    })
}

fn key_from(bytes: Vec<u8>) -> Result<[u8; 32], sqlx::Error> {
    bytes
        .try_into()
        .map_err(|_| sqlx::Error::Decode("corrupt device public key".into()))
}

pub(super) fn device_from(row: &SqliteRow, prefix: &str) -> Result<DeviceRow, sqlx::Error> {
    let col = |name: &str| format!("{prefix}{name}");
    Ok(DeviceRow {
        id: row.try_get(col("id").as_str())?,
        user_id: row.try_get(col("user_id").as_str())?,
        public_key: key_from(row.try_get(col("public_key").as_str())?)?,
        name: row.try_get(col("name").as_str())?,
        created_at: row.try_get(col("created_at").as_str())?,
        last_seen_at: row.try_get(col("last_seen_at").as_str())?,
    })
}

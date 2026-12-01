mod avatars;
mod devices;
mod error;
mod friends;
mod invitations;
mod rows;
mod sessions;
#[cfg(test)]
mod tests;
mod usage;
mod users;

use std::borrow::Cow;
use std::path::Path;
use std::time::Duration;

use sqlx::migrate::{Migration, MigrationType, Migrator};
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::{AssertSqlSafe, SqlSafeStr};

pub use error::{DbError, DbResult};
pub use rows::{
    AdminUserRow, DeviceRow, FriendOutcome, FriendRequestRow, InvitationRow, SessionRow, UserRow,
};

pub const DATABASE_FILE: &str = "coroom.db";

const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "accounts",
        include_str!("../migrations/0001_accounts.sql"),
    ),
    (2, "avatars", include_str!("../migrations/0002_avatars.sql")),
];

#[derive(Debug, Clone)]
pub struct Db {
    pool: SqlitePool,
}

fn sql(text: String) -> impl SqlSafeStr {
    AssertSqlSafe(text)
}

fn as_u64(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

impl Db {
    pub async fn open(path: &Path) -> DbResult<Self> {
        if let Some(dir) = path.parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir).map_err(|err| DbError::Sqlx(sqlx::Error::Io(err)))?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await?;
        let db = Self { pool };
        db.migrate().await?;
        Ok(db)
    }

    pub async fn migrate(&self) -> DbResult<()> {
        let migrations = MIGRATIONS
            .iter()
            .map(|(version, description, text)| {
                Migration::new(
                    *version,
                    Cow::Borrowed(*description),
                    MigrationType::Simple,
                    (*text).into_sql_str(),
                    false,
                )
            })
            .collect();
        Migrator::with_migrations(migrations)
            .run(&self.pool)
            .await
            .map_err(DbError::Migrate)
    }

    pub async fn backup(&self, path: &Path) -> DbResult<()> {
        if path.exists() {
            return Err(DbError::Conflict("backup file already exists"));
        }
        sqlx::query("VACUUM INTO ?")
            .bind(path.to_string_lossy().into_owned())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

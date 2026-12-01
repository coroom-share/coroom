use sqlx::Row;

use super::rows::{USER_COLUMNS, user_from};
use super::{AdminUserRow, Db, DbError, DbResult, UserRow, as_u64, sql};
use crate::clock;

impl Db {
    pub async fn count_users(&self) -> DbResult<u64> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&self.pool)
            .await?;
        Ok(as_u64(count))
    }

    pub async fn has_admin(&self) -> DbResult<bool> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE is_admin = 1")
            .fetch_one(&self.pool)
            .await?;
        Ok(count > 0)
    }

    pub async fn create_first_admin(
        &self,
        username: &str,
        display_name: &str,
        password_hash: &str,
    ) -> DbResult<Option<UserRow>> {
        let result = sqlx::query(
            "INSERT INTO users (username, display_name, password_hash, is_admin, disabled, \
             created_at) SELECT ?, ?, ?, 1, 0, ? WHERE NOT EXISTS (SELECT 1 FROM users WHERE \
             is_admin = 1)",
        )
        .bind(username)
        .bind(display_name)
        .bind(password_hash)
        .bind(clock::now())
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            return Ok(None);
        }
        self.user_by_id(result.last_insert_rowid()).await
    }

    pub async fn create_user(
        &self,
        username: &str,
        display_name: &str,
        password_hash: &str,
        is_admin: bool,
    ) -> DbResult<UserRow> {
        let result = sqlx::query(
            "INSERT INTO users (username, display_name, password_hash, is_admin, disabled, \
             created_at) VALUES (?, ?, ?, ?, 0, ?)",
        )
        .bind(username)
        .bind(display_name)
        .bind(password_hash)
        .bind(i64::from(is_admin))
        .bind(clock::now())
        .execute(&self.pool)
        .await
        .map_err(DbError::username_taken)?;
        self.user_by_id(result.last_insert_rowid())
            .await?
            .ok_or(DbError::NotFound("newly created user"))
    }

    pub async fn user_by_name(&self, username: &str) -> DbResult<Option<UserRow>> {
        let row = sqlx::query(sql(format!(
            "SELECT {USER_COLUMNS} FROM users u WHERE u.username = ?"
        )))
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(user_from).transpose()?)
    }

    pub async fn user_by_id(&self, id: i64) -> DbResult<Option<UserRow>> {
        let row = sqlx::query(sql(format!(
            "SELECT {USER_COLUMNS} FROM users u WHERE u.id = ?"
        )))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(user_from).transpose()?)
    }

    pub async fn list_users(&self) -> DbResult<Vec<AdminUserRow>> {
        let rows = sqlx::query(sql(format!(
            "SELECT {USER_COLUMNS}, COUNT(d.id) AS devices, MAX(d.last_seen_at) AS last_seen_at \
             FROM users u LEFT JOIN devices d ON d.user_id = u.id GROUP BY u.id \
             ORDER BY u.username COLLATE NOCASE"
        )))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(AdminUserRow {
                    user: user_from(row)?,
                    devices: row.try_get("devices")?,
                    last_seen_at: row.try_get("last_seen_at")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(DbError::from)
    }

    pub async fn update_user(
        &self,
        id: i64,
        display_name: Option<&str>,
        is_admin: Option<bool>,
        disabled: Option<bool>,
    ) -> DbResult<()> {
        let result = sqlx::query(
            "UPDATE users SET display_name = COALESCE(?, display_name), \
             is_admin = COALESCE(?, is_admin), disabled = COALESCE(?, disabled) WHERE id = ?",
        )
        .bind(display_name)
        .bind(is_admin.map(i64::from))
        .bind(disabled.map(i64::from))
        .bind(id)
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            return Err(DbError::NotFound("user"));
        }
        Ok(())
    }

    pub async fn delete_user(&self, id: i64) -> DbResult<bool> {
        let result = sqlx::query("DELETE FROM users WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn count_active_admins(&self) -> DbResult<u64> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE is_admin = 1 AND disabled = 0")
                .fetch_one(&self.pool)
                .await?;
        Ok(as_u64(count))
    }

    pub async fn set_password(&self, id: i64, password_hash: &str) -> DbResult<()> {
        let mut tx = self.pool.begin().await?;
        let result = sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
            .bind(password_hash)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if result.rows_affected() == 0 {
            return Err(DbError::NotFound("user"));
        }
        sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

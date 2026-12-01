use sqlx::Row;

use super::{Db, DbError, DbResult, as_u64};
use crate::clock;

impl Db {
    pub async fn set_avatar(&self, user: i64, png: &[u8], version: u64) -> DbResult<()> {
        let version = i64::try_from(version).map_err(|_| DbError::NotFound("avatar version"))?;
        let mut tx = self.pool.begin().await?;
        let result = sqlx::query("UPDATE users SET avatar_version = ? WHERE id = ?")
            .bind(version)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        if result.rows_affected() == 0 {
            return Err(DbError::NotFound("user"));
        }
        sqlx::query(
            "INSERT INTO avatars (user_id, png, updated_at) VALUES (?, ?, ?) \
             ON CONFLICT (user_id) DO UPDATE SET png = excluded.png, \
             updated_at = excluded.updated_at",
        )
        .bind(user)
        .bind(png)
        .bind(clock::now())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_avatar(&self, user: i64) -> DbResult<bool> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE users SET avatar_version = NULL WHERE id = ?")
            .bind(user)
            .execute(&mut *tx)
            .await?;
        let result = sqlx::query("DELETE FROM avatars WHERE user_id = ?")
            .bind(user)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn avatar(&self, user: i64) -> DbResult<Option<(u64, Vec<u8>)>> {
        let row = sqlx::query(
            "SELECT u.avatar_version, a.png FROM users u JOIN avatars a ON a.user_id = u.id \
             WHERE u.id = ? AND u.avatar_version IS NOT NULL AND u.disabled = 0",
        )
        .bind(user)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let version: i64 = row.try_get("avatar_version")?;
        Ok(Some((as_u64(version), row.try_get("png")?)))
    }
}

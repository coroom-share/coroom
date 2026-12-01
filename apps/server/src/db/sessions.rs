use sqlx::Row;

use super::rows::{USER_COLUMNS, device_from, user_from};
use super::{Db, DbResult, SessionRow, sql};
use crate::clock;

impl Db {
    pub async fn create_session(
        &self,
        token_hash: &[u8; 32],
        user_id: i64,
        device_id: Option<i64>,
        expires_at: i64,
    ) -> DbResult<()> {
        let mut tx = self.pool.begin().await?;
        if let Some(device) = device_id {
            sqlx::query("DELETE FROM sessions WHERE device_id = ?")
                .bind(device)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT INTO sessions (token_hash, user_id, device_id, created_at, expires_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(token_hash.as_slice())
        .bind(user_id)
        .bind(device_id)
        .bind(clock::now())
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn session(&self, token_hash: &[u8; 32]) -> DbResult<Option<SessionRow>> {
        let row = sqlx::query(sql(format!(
            "SELECT s.id AS session_id, s.expires_at AS session_expires_at, {USER_COLUMNS}, \
             d.id AS d_id, d.user_id AS d_user_id, d.public_key AS d_public_key, d.name AS d_name, \
             d.created_at AS d_created_at, d.last_seen_at AS d_last_seen_at \
             FROM sessions s JOIN users u ON u.id = s.user_id \
             LEFT JOIN devices d ON d.id = s.device_id \
             WHERE s.token_hash = ? AND s.expires_at > ?"
        )))
        .bind(token_hash.as_slice())
        .bind(clock::now())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let device_id: Option<i64> = row.try_get("d_id")?;
        let device = match device_id {
            Some(_) => Some(device_from(&row, "d_")?),
            None => None,
        };
        Ok(Some(SessionRow {
            id: row.try_get("session_id")?,
            user: user_from(&row)?,
            device,
            expires_at: row.try_get("session_expires_at")?,
        }))
    }

    pub async fn delete_session(&self, id: i64) -> DbResult<()> {
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_user_sessions(&self, user_id: i64) -> DbResult<()> {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn purge_expired(&self) -> DbResult<u64> {
        let result = sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
            .bind(clock::now())
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }
}

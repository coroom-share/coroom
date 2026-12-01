use super::rows::device_from;
use super::{Db, DbError, DbResult, DeviceRow};
use crate::clock;

impl Db {
    pub async fn upsert_device(
        &self,
        user_id: i64,
        public_key: &[u8; 32],
        name: &str,
    ) -> DbResult<(DeviceRow, Option<i64>)> {
        let now = clock::now();
        let mut tx = self.pool.begin().await?;
        let existing = sqlx::query("SELECT * FROM devices WHERE public_key = ?")
            .bind(public_key.as_slice())
            .fetch_optional(&mut *tx)
            .await?;
        let mut moved_from = None;
        if let Some(row) = existing {
            let device = device_from(&row, "")?;
            if device.user_id == user_id {
                sqlx::query("UPDATE devices SET name = ?, last_seen_at = ? WHERE id = ?")
                    .bind(name)
                    .bind(now)
                    .bind(device.id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                let device = DeviceRow {
                    name: name.to_owned(),
                    last_seen_at: now,
                    ..device
                };
                return Ok((device, None));
            }
            sqlx::query("DELETE FROM devices WHERE id = ?")
                .bind(device.id)
                .execute(&mut *tx)
                .await?;
            moved_from = Some(device.user_id);
        }
        let result = sqlx::query(
            "INSERT INTO devices (user_id, public_key, name, created_at, last_seen_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(public_key.as_slice())
        .bind(name)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        let device = DeviceRow {
            id: result.last_insert_rowid(),
            user_id,
            public_key: *public_key,
            name: name.to_owned(),
            created_at: now,
            last_seen_at: now,
        };
        Ok((device, moved_from))
    }

    pub async fn devices(&self, user_id: i64) -> DbResult<Vec<DeviceRow>> {
        let rows = sqlx::query(
            "SELECT * FROM devices WHERE user_id = ? ORDER BY last_seen_at DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| device_from(row, "").map_err(DbError::from))
            .collect()
    }

    pub async fn delete_device(&self, user_id: i64, device_id: i64) -> DbResult<bool> {
        let result = sqlx::query("DELETE FROM devices WHERE id = ? AND user_id = ?")
            .bind(device_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn touch_device(&self, id: i64) -> DbResult<()> {
        sqlx::query("UPDATE devices SET last_seen_at = ? WHERE id = ?")
            .bind(clock::now())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

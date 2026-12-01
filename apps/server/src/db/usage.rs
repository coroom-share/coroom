use sqlx::Row;

use super::{Db, DbError, DbResult, as_u64};

impl Db {
    pub async fn add_usage(&self, user: i64, day: i64, bytes: u64) -> DbResult<()> {
        sqlx::query(
            "INSERT INTO relay_usage (user_id, day, bytes) VALUES (?, ?, ?) \
             ON CONFLICT (user_id, day) DO UPDATE SET bytes = bytes + excluded.bytes",
        )
        .bind(user)
        .bind(day)
        .bind(i64::try_from(bytes).unwrap_or(i64::MAX))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn usage_days(&self, user: i64, first: i64, last: i64) -> DbResult<Vec<(i64, u64)>> {
        let rows = sqlx::query(
            "SELECT day, bytes FROM relay_usage WHERE user_id = ? AND day BETWEEN ? AND ? \
             ORDER BY day",
        )
        .bind(user)
        .bind(first)
        .bind(last)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| Ok((row.try_get("day")?, as_u64(row.try_get("bytes")?))))
            .collect::<Result<_, sqlx::Error>>()
            .map_err(DbError::from)
    }

    pub async fn usage_sum(&self, user: i64, first: i64, last: i64) -> DbResult<u64> {
        let sum: Option<i64> = sqlx::query_scalar(
            "SELECT SUM(bytes) FROM relay_usage WHERE user_id = ? AND day BETWEEN ? AND ?",
        )
        .bind(user)
        .bind(first)
        .bind(last)
        .fetch_one(&self.pool)
        .await?;
        Ok(as_u64(sum.unwrap_or(0)))
    }

    pub async fn usage_by_user(&self, first: i64, last: i64) -> DbResult<Vec<(i64, String, u64)>> {
        let rows = sqlx::query(
            "SELECT u.id, u.username, SUM(r.bytes) AS bytes FROM relay_usage r \
             JOIN users u ON u.id = r.user_id WHERE r.day BETWEEN ? AND ? \
             GROUP BY u.id ORDER BY bytes DESC, u.username",
        )
        .bind(first)
        .bind(last)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok((
                    row.try_get("id")?,
                    row.try_get("username")?,
                    as_u64(row.try_get("bytes")?),
                ))
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(DbError::from)
    }

    pub async fn usage_total_day(&self, day: i64) -> DbResult<u64> {
        let sum: Option<i64> =
            sqlx::query_scalar("SELECT SUM(bytes) FROM relay_usage WHERE day = ?")
                .bind(day)
                .fetch_one(&self.pool)
                .await?;
        Ok(as_u64(sum.unwrap_or(0)))
    }
}

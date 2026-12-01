use sqlx::Row;

use super::rows::{USER_COLUMNS, user_from};
use super::{Db, DbError, DbResult, FriendOutcome, FriendRequestRow, UserRow, sql};
use crate::clock;

fn pair(a: i64, b: i64) -> (i64, i64) {
    if a < b { (a, b) } else { (b, a) }
}

async fn befriend(tx: &mut sqlx::SqliteConnection, a: i64, b: i64) -> Result<(), sqlx::Error> {
    let (x, y) = pair(a, b);
    sqlx::query(
        "DELETE FROM friend_requests WHERE (from_user = ? AND to_user = ?) OR \
                 (from_user = ? AND to_user = ?)",
    )
    .bind(a)
    .bind(b)
    .bind(b)
    .bind(a)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT OR IGNORE INTO friendships (user_a, user_b, created_at) VALUES (?, ?, ?)")
        .bind(x)
        .bind(y)
        .bind(clock::now())
        .execute(&mut *tx)
        .await?;
    Ok(())
}

impl Db {
    pub async fn are_friends(&self, a: i64, b: i64) -> DbResult<bool> {
        let (x, y) = pair(a, b);
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM friendships WHERE user_a = ? AND user_b = ?")
                .bind(x)
                .bind(y)
                .fetch_one(&self.pool)
                .await?;
        Ok(count > 0)
    }

    pub async fn friends(&self, user: i64) -> DbResult<Vec<UserRow>> {
        let rows = sqlx::query(sql(format!(
            "SELECT {USER_COLUMNS} FROM friendships f JOIN users u ON u.id = \
             CASE WHEN f.user_a = ? THEN f.user_b ELSE f.user_a END \
             WHERE f.user_a = ? OR f.user_b = ? ORDER BY u.username COLLATE NOCASE"
        )))
        .bind(user)
        .bind(user)
        .bind(user)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(user_from)
            .collect::<Result<_, _>>()
            .map_err(DbError::from)
    }

    pub async fn friend_ids(&self, user: i64) -> DbResult<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT CASE WHEN user_a = ? THEN user_b ELSE user_a END FROM friendships \
             WHERE user_a = ? OR user_b = ?",
        )
        .bind(user)
        .bind(user)
        .bind(user)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn friend_requests(
        &self,
        user: i64,
        incoming: bool,
    ) -> DbResult<Vec<FriendRequestRow>> {
        let (mine, other) = if incoming {
            ("to_user", "from_user")
        } else {
            ("from_user", "to_user")
        };
        let rows = sqlx::query(sql(format!(
            "SELECT r.id AS request_id, r.from_user, r.to_user, r.created_at AS request_created_at, \
             {USER_COLUMNS} FROM friend_requests r JOIN users u ON u.id = r.{other} \
             WHERE r.{mine} = ? ORDER BY r.id"
        )))
        .bind(user)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(FriendRequestRow {
                    id: row.try_get("request_id")?,
                    from_user: row.try_get("from_user")?,
                    to_user: row.try_get("to_user")?,
                    other: user_from(row)?,
                    created_at: row.try_get("request_created_at")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(DbError::from)
    }

    pub async fn request_friend(&self, from: i64, to: i64) -> DbResult<FriendOutcome> {
        if self.are_friends(from, to).await? {
            return Ok(FriendOutcome::AlreadyFriends);
        }
        let mut tx = self.pool.begin().await?;
        let reverse: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM friend_requests WHERE from_user = ? AND to_user = ?",
        )
        .bind(to)
        .bind(from)
        .fetch_optional(&mut *tx)
        .await?;
        if reverse.is_some() {
            befriend(&mut tx, from, to).await?;
            tx.commit().await?;
            return Ok(FriendOutcome::Accepted);
        }
        let inserted = sqlx::query(
            "INSERT OR IGNORE INTO friend_requests (from_user, to_user, created_at) \
             VALUES (?, ?, ?)",
        )
        .bind(from)
        .bind(to)
        .bind(clock::now())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        tx.commit().await?;
        Ok(if inserted == 1 {
            FriendOutcome::Requested
        } else {
            FriendOutcome::AlreadyRequested
        })
    }

    pub async fn accept_friend(&self, request: i64, user: i64) -> DbResult<i64> {
        let mut tx = self.pool.begin().await?;
        let from: Option<i64> = sqlx::query_scalar(
            "SELECT from_user FROM friend_requests WHERE id = ? AND to_user = ?",
        )
        .bind(request)
        .bind(user)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(from) = from else {
            return Err(DbError::NotFound("friend request"));
        };
        befriend(&mut tx, from, user).await?;
        tx.commit().await?;
        Ok(from)
    }

    pub async fn delete_friend_request(&self, request: i64, user: i64) -> DbResult<bool> {
        let result = sqlx::query(
            "DELETE FROM friend_requests WHERE id = ? AND (from_user = ? OR to_user = ?)",
        )
        .bind(request)
        .bind(user)
        .bind(user)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    pub async fn remove_friend(&self, a: i64, b: i64) -> DbResult<bool> {
        let (x, y) = pair(a, b);
        let result = sqlx::query("DELETE FROM friendships WHERE user_a = ? AND user_b = ?")
            .bind(x)
            .bind(y)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() == 1)
    }
}

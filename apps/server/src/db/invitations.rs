use sqlx::Row;

use super::{Db, DbError, DbResult, InvitationRow, UserRow};
use crate::clock;

impl Db {
    pub async fn create_invitation(
        &self,
        code_hash: &[u8; 32],
        hint: &str,
        note: &str,
        created_by: i64,
        expires_at: i64,
    ) -> DbResult<InvitationRow> {
        let now = clock::now();
        let result = sqlx::query(
            "INSERT INTO invitations (code_hash, hint, note, created_by, created_at, expires_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(code_hash.as_slice())
        .bind(hint)
        .bind(note)
        .bind(created_by)
        .bind(now)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;
        Ok(InvitationRow {
            id: result.last_insert_rowid(),
            hint: hint.to_owned(),
            note: note.to_owned(),
            created_at: now,
            expires_at,
            used_at: None,
            used_by: None,
            revoked_at: None,
        })
    }

    pub async fn list_invitations(&self) -> DbResult<Vec<InvitationRow>> {
        let rows = sqlx::query(
            "SELECT i.id, i.hint, i.note, i.created_at, i.expires_at, i.used_at, i.revoked_at, \
             u.username AS used_by FROM invitations i LEFT JOIN users u ON u.id = i.used_by \
             ORDER BY i.id DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(InvitationRow {
                    id: row.try_get("id")?,
                    hint: row.try_get("hint")?,
                    note: row.try_get("note")?,
                    created_at: row.try_get("created_at")?,
                    expires_at: row.try_get("expires_at")?,
                    used_at: row.try_get("used_at")?,
                    used_by: row.try_get("used_by")?,
                    revoked_at: row.try_get("revoked_at")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(DbError::from)
    }

    pub async fn revoke_invitation(&self, id: i64) -> DbResult<bool> {
        let result = sqlx::query(
            "UPDATE invitations SET revoked_at = ? WHERE id = ? AND used_at IS NULL AND \
             revoked_at IS NULL",
        )
        .bind(clock::now())
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    pub async fn redeem_invitation(
        &self,
        code_hash: &[u8; 32],
        username: &str,
        display_name: &str,
        password_hash: &str,
    ) -> DbResult<UserRow> {
        let now = clock::now();
        let mut tx = self.pool.begin().await?;
        let invitation: Option<i64> = sqlx::query_scalar(
            "UPDATE invitations SET used_at = ? WHERE code_hash = ? AND used_at IS NULL AND \
             revoked_at IS NULL AND expires_at > ? RETURNING id",
        )
        .bind(now)
        .bind(code_hash.as_slice())
        .bind(now)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(invitation) = invitation else {
            return Err(DbError::NotFound("invitation"));
        };
        let result = sqlx::query(
            "INSERT INTO users (username, display_name, password_hash, is_admin, disabled, \
             created_at) VALUES (?, ?, ?, 0, 0, ?)",
        )
        .bind(username)
        .bind(display_name)
        .bind(password_hash)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(DbError::username_taken)?;
        let user_id = result.last_insert_rowid();
        sqlx::query("UPDATE invitations SET used_by = ? WHERE id = ?")
            .bind(user_id)
            .bind(invitation)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.user_by_id(user_id)
            .await?
            .ok_or(DbError::NotFound("newly created user"))
    }
}

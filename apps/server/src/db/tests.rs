use super::*;

#[tokio::test]
async fn migrations_are_idempotent_and_wal_is_on() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let db = Db::open(&dir.path().join(DATABASE_FILE))
        .await
        .expect("database");
    db.migrate().await.expect("second migration");
    let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&db.pool)
        .await
        .expect("pragma");
    assert_eq!(mode.to_ascii_lowercase(), "wal");
    db.close().await;
    let again = Db::open(&dir.path().join(DATABASE_FILE))
        .await
        .expect("reopen");
    assert_eq!(again.count_users().await.expect("users"), 0);
}

use coroom_server::db::{Db, DbError};

use super::db;

#[tokio::test]
async fn usage_accumulates_per_day_and_backup_restores() {
    let (db, dir) = db().await;
    let ana = db.create_user("ana", "Ana", "h", false).await.expect("ana");
    db.add_usage(ana.id, 100, 10).await.expect("usage");
    db.add_usage(ana.id, 100, 5).await.expect("usage");
    db.add_usage(ana.id, 101, 7).await.expect("usage");
    assert_eq!(db.usage_sum(ana.id, 100, 101).await.expect("sum"), 22);
    assert_eq!(
        db.usage_days(ana.id, 100, 100).await.expect("days"),
        vec![(100, 15)]
    );
    assert_eq!(
        db.usage_by_user(0, 1000).await.expect("per user"),
        vec![(ana.id, "ana".to_owned(), 22)]
    );
    assert_eq!(db.usage_total_day(101).await.expect("day"), 7);
    let copy = dir.path().join("backup.db");
    db.backup(&copy).await.expect("backup");
    assert!(matches!(db.backup(&copy).await, Err(DbError::Conflict(_))));
    let restored = Db::open(&copy).await.expect("restored backup");
    assert_eq!(
        restored
            .user_by_name("ana")
            .await
            .expect("lookup")
            .map(|u| u.id),
        Some(ana.id)
    );
    assert_eq!(restored.usage_sum(ana.id, 0, 1000).await.expect("sum"), 22);
}

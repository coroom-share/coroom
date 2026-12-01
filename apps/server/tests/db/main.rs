mod social;
mod usage;

use coroom_server::clock;
use coroom_server::db::{DATABASE_FILE, Db, DbError};

async fn db() -> (Db, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temporary directory");
    let db = Db::open(&dir.path().join(DATABASE_FILE))
        .await
        .expect("database");
    (db, dir)
}

#[tokio::test]
async fn the_first_admin_is_created_once() {
    let (db, _dir) = db().await;
    let admin = db
        .create_first_admin("admin", "Admin", "hash")
        .await
        .expect("create")
        .expect("first admin");
    assert!(admin.is_admin);
    assert!(
        db.create_first_admin("other", "Other", "hash")
            .await
            .expect("create")
            .is_none()
    );
    assert!(matches!(
        db.create_user("ADMIN", "Admin", "hash", false).await,
        Err(DbError::Conflict("username"))
    ));
    assert_eq!(
        db.user_by_name("Admin")
            .await
            .expect("lookup")
            .map(|u| u.id),
        Some(admin.id)
    );
}

#[tokio::test]
async fn devices_belong_to_one_account_and_sessions_are_one_per_device() {
    let (db, _dir) = db().await;
    let ana = db.create_user("ana", "Ana", "h", false).await.expect("ana");
    let bea = db.create_user("bea", "Bea", "h", false).await.expect("bea");
    let (device, _) = db
        .upsert_device(ana.id, &[1; 32], "laptop")
        .await
        .expect("device");
    let (again, moved) = db
        .upsert_device(ana.id, &[1; 32], "desktop")
        .await
        .expect("device");
    assert_eq!(device.id, again.id);
    assert_eq!(moved, None);
    db.create_session(&[7; 32], ana.id, Some(device.id), clock::now() + 60)
        .await
        .expect("session");
    db.create_session(&[8; 32], ana.id, Some(device.id), clock::now() + 60)
        .await
        .expect("new session");
    assert!(db.session(&[7; 32]).await.expect("session").is_none());
    let session = db.session(&[8; 32]).await.expect("session").expect("valid");
    assert_eq!(session.user.id, ana.id);
    assert_eq!(session.device.map(|d| d.public_key), Some([1; 32]));
    db.create_session(&[9; 32], ana.id, None, clock::now() - 1)
        .await
        .expect("expired");
    assert!(db.session(&[9; 32]).await.expect("session").is_none());
    assert_eq!(db.purge_expired().await.expect("purge"), 1);

    let (moved, from) = db
        .upsert_device(bea.id, &[1; 32], "laptop")
        .await
        .expect("moves to bea");
    assert_eq!(from, Some(ana.id));
    assert_eq!(moved.user_id, bea.id);
    assert!(db.session(&[8; 32]).await.expect("session").is_none());
    assert!(db.devices(ana.id).await.expect("list").is_empty());
    assert_eq!(db.devices(bea.id).await.expect("list").len(), 1);
    assert!(db.user_by_id(ana.id).await.expect("ana").is_some());
}

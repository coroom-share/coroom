use coroom_server::clock;
use coroom_server::db::Db;
use coroom_server::quota::Quota;

#[tokio::test]
async fn charges_accumulate_and_the_quota_cuts() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let db = Db::open(&dir.path().join("coroom.db"))
        .await
        .expect("database");
    let ana = db.create_user("ana", "Ana", "h", false).await.expect("ana");
    let today = clock::day_of(clock::now());
    db.add_usage(ana.id, today, 600)
        .await
        .expect("earlier usage");

    let quota = Quota::new(db.clone(), Some(1_000));
    quota.load(ana.id).await.expect("load");
    assert_eq!(quota.month_total(ana.id), 600);
    assert!(!quota.exceeded(ana.id));
    assert!(quota.charge(ana.id, 300));
    assert!(!quota.charge(ana.id, 100), "reaches the quota");
    assert!(quota.exceeded(ana.id));
    assert_eq!(quota.pending_today(), 400);
    quota.flush().await;
    assert_eq!(quota.pending_today(), 0);
    assert_eq!(
        db.usage_sum(ana.id, today, today).await.expect("sum"),
        1_000
    );
    let again = Quota::new(db.clone(), Some(1_000));
    again.load(ana.id).await.expect("load");
    assert!(again.exceeded(ana.id));
    let unlimited = Quota::new(db, None);
    assert!(unlimited.charge(ana.id, u64::MAX / 2));
    assert!(!unlimited.exceeded(ana.id));
}

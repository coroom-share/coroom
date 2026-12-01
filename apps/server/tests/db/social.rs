use coroom_server::clock;
use coroom_server::db::{DbError, FriendOutcome};

use super::db;

#[tokio::test]
async fn invitations_are_single_use_and_expire() {
    let (db, _dir) = db().await;
    let admin = db
        .create_user("admin", "Admin", "h", true)
        .await
        .expect("admin");
    db.create_invitation(&[1; 32], "ABCD", "for Ana", admin.id, clock::now() + 60)
        .await
        .expect("invitation");
    let ana = db
        .redeem_invitation(&[1; 32], "ana", "Ana", "h")
        .await
        .expect("redeem");
    assert_eq!(ana.username, "ana");
    assert!(matches!(
        db.redeem_invitation(&[1; 32], "bea", "Bea", "h").await,
        Err(DbError::NotFound(_))
    ));
    db.create_invitation(&[2; 32], "EFGH", "", admin.id, clock::now() - 1)
        .await
        .expect("expired");
    assert!(matches!(
        db.redeem_invitation(&[2; 32], "bea", "Bea", "h").await,
        Err(DbError::NotFound(_))
    ));
    let third = db
        .create_invitation(&[3; 32], "IJKL", "", admin.id, clock::now() + 60)
        .await
        .expect("third");
    assert!(matches!(
        db.redeem_invitation(&[3; 32], "ana", "Ana", "h").await,
        Err(DbError::Conflict(_))
    ));
    let list = db.list_invitations().await.expect("list");
    let state = |id: i64| {
        list.iter()
            .find(|row| row.id == id)
            .map(|row| row.state(clock::now()))
    };
    assert_eq!(state(third.id), Some("pending"));
    assert!(db.revoke_invitation(third.id).await.expect("revoke"));
    assert!(!db.revoke_invitation(third.id).await.expect("revoke twice"));
    let used = list.iter().find(|row| row.hint == "ABCD").expect("used");
    assert_eq!(used.used_by.as_deref(), Some("ana"));
    assert_eq!(used.state(clock::now()), "used");
}

#[tokio::test]
async fn friendship_needs_both_sides() {
    let (db, _dir) = db().await;
    let ana = db.create_user("ana", "Ana", "h", false).await.expect("ana");
    let bea = db.create_user("bea", "Bea", "h", false).await.expect("bea");
    assert_eq!(
        db.request_friend(ana.id, bea.id).await.expect("request"),
        FriendOutcome::Requested
    );
    assert_eq!(
        db.request_friend(ana.id, bea.id).await.expect("repeat"),
        FriendOutcome::AlreadyRequested
    );
    assert!(!db.are_friends(ana.id, bea.id).await.expect("friends"));
    let incoming = db.friend_requests(bea.id, true).await.expect("incoming");
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].other.username, "ana");
    assert_eq!(
        db.accept_friend(incoming[0].id, bea.id)
            .await
            .expect("accept"),
        ana.id
    );
    assert!(db.are_friends(bea.id, ana.id).await.expect("friends"));
    assert_eq!(db.friend_ids(ana.id).await.expect("ids"), vec![bea.id]);
    assert_eq!(
        db.request_friend(bea.id, ana.id).await.expect("already"),
        FriendOutcome::AlreadyFriends
    );
    assert!(db.remove_friend(bea.id, ana.id).await.expect("remove"));
    assert!(!db.are_friends(ana.id, bea.id).await.expect("friends"));
    db.request_friend(ana.id, bea.id).await.expect("request");
    assert_eq!(
        db.request_friend(bea.id, ana.id).await.expect("crossed"),
        FriendOutcome::Accepted
    );
    assert!(
        db.friend_requests(ana.id, false)
            .await
            .expect("outgoing")
            .is_empty()
    );
}

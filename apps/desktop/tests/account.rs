mod common;

use std::sync::Arc;

use common::TestServer;
use coroom_desktop::account;

#[test]
fn account_calls_share_one_connection() {
    let server = TestServer::start();
    let a = server.config();
    let b = server.config();
    server.befriend(&a, &b);
    let session = server.session(&a);

    let friends = account::list_friends(&session).expect("friends");
    assert_eq!(friends.friends.len(), 1);
    account::usage(&session).expect("use");
    let from_another_thread = {
        let session = session.clone();
        std::thread::spawn(move || account::devices(&session))
            .join()
            .expect("thread")
    };
    assert_eq!(from_another_thread.expect("devices").devices.len(), 1);

    let api = session.api().expect("cliente");
    assert!(Arc::ptr_eq(
        &api,
        &server.session(&a).api().expect("cliente")
    ));
    assert_eq!(api.h3_connections(), 1);

    let other = server.session(&b).api().expect("cliente");
    assert!(!Arc::ptr_eq(&api, &other));
}

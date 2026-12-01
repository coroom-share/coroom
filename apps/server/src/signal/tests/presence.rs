use tokio::sync::{mpsc, oneshot};

use coroom_transport::proto::signal::SignalMessage;

use super::{COMPUTER, account, session};
use crate::relay::Relay;
use crate::signal::{Hub, HubConfig, SESSION_QUEUE};

#[test]
fn a_late_offline_announcement_does_not_overtake_online() {
    let hub = Hub::new(HubConfig::new(8), Relay::new());
    let (tx, mut friend_rx) = mpsc::channel(SESSION_QUEUE);
    let (close, _closed) = oneshot::channel();
    let friend = account(Some(1), "Bea", COMPUTER);
    hub.register(tx, close, friend).expect("friend session");
    let lobby = session(&hub, Some(2));
    assert_eq!(hub.leave(lobby).last, Some(2));
    let (host, first) = {
        let (tx, _rx) = mpsc::channel(SESSION_QUEUE);
        let (close, _closed) = oneshot::channel();
        let account = account(Some(2), "Ana", COMPUTER);
        hub.register(tx, close, account).expect("room session")
    };
    assert!(first);
    hub.announce(2, &[1], true);
    hub.announce(2, &[1], false);
    let mut seen = Vec::new();
    while let Ok(message) = friend_rx.try_recv() {
        seen.push(message);
    }
    assert_eq!(
        seen,
        [SignalMessage::Presence {
            user: 2,
            online: true
        }],
        "the stale announcement is dropped"
    );
    assert_eq!(hub.leave(host).last, Some(2));
    hub.announce(2, &[1], false);
    assert_eq!(
        friend_rx.try_recv().ok(),
        Some(SignalMessage::Presence {
            user: 2,
            online: false
        })
    );
}

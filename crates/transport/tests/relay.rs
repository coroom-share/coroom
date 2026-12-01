use coroom_transport::proto::relay::COOKIE_LEN;
use coroom_transport::relay::{bind_mac, bound_mac, mac_eq, token_id};

#[test]
fn signatures_depend_on_the_token_and_the_cookie() {
    let token = [7u8; 32];
    let id = token_id(&token);
    assert_ne!(id, token_id(&[8u8; 32]));
    let a = bind_mac(&token, &id, &[1; COOKIE_LEN]);
    assert!(mac_eq(&a, &bind_mac(&token, &id, &[1; COOKIE_LEN])));
    assert!(!mac_eq(&a, &bind_mac(&token, &id, &[2; COOKIE_LEN])));
    assert!(!mac_eq(&a, &bind_mac(&[8u8; 32], &id, &[1; COOKIE_LEN])));
    assert!(!mac_eq(&a, &bound_mac(&token, &[1; COOKIE_LEN], 0, 40)));
}

#![allow(missing_docs)]

#[test]
fn transport_errors_become_account_error_kinds() {
    use coroom_session::account::AccountError;
    use coroom_transport::TransportError;
    let api = |code: &str| TransportError::Api {
        status: 400,
        code: code.to_owned(),
        message: "the server's text".to_owned(),
    };
    let cases = [
        (api("invalid_credentials"), AccountError::Credentials),
        (api("unauthorized"), AccountError::Credentials),
        (api("too_many_attempts"), AccountError::TooManyAttempts),
        (api("too_many_requests"), AccountError::TooManyAttempts),
        (api("username_taken"), AccountError::NameTaken),
        (api("invalid_invitation"), AccountError::Invitation),
        (api("invitations_disabled"), AccountError::Invitation),
        (
            api("internal"),
            AccountError::Server("internal: the server's text".to_owned()),
        ),
        (
            TransportError::Tls("unknown issuer".to_owned()),
            AccountError::Certificate("unknown issuer".to_owned()),
        ),
        (
            TransportError::InvalidUrl("no host".to_owned()),
            AccountError::InvalidAddress("no host".to_owned()),
        ),
    ];
    for (transport, expected) in cases {
        assert_eq!(AccountError::from(transport), expected);
    }
    assert!(matches!(
        AccountError::from(TransportError::Unreachable),
        AccountError::Unreachable(_)
    ));
    assert!(matches!(
        AccountError::from(TransportError::Timeout("login")),
        AccountError::Unreachable(_)
    ));
    assert_eq!(
        AccountError::from("keyring locked".to_owned()),
        AccountError::Local("keyring locked".to_owned())
    );
}

#[test]
fn friend_errors_keep_their_kind() {
    use coroom_session::account::{AccountError, FriendChange, FriendError};
    use coroom_transport::TransportError;
    let api = |code: &str| TransportError::Api {
        status: 404,
        code: code.to_owned(),
        message: "the server's text".to_owned(),
    };
    assert_eq!(
        FriendError::from(api("user_not_found")),
        FriendError::NoSuchUser
    );
    assert_eq!(
        FriendError::from(api("not_found")),
        FriendError::NoSuchRequest
    );
    assert_eq!(
        FriendError::from(api("not_friends")),
        FriendError::NotFriends
    );
    assert_eq!(
        FriendError::from(api("too_many_requests")),
        FriendError::Account(AccountError::TooManyAttempts)
    );
    assert!(matches!(
        FriendError::from(TransportError::Unreachable),
        FriendError::Account(AccountError::Unreachable(_))
    ));
    assert_eq!(
        FriendError::from("no session".to_owned()),
        FriendError::Account(AccountError::Local("no session".to_owned()))
    );
    assert_eq!(
        String::from(FriendChange::Befriended("Ana".to_owned())),
        "You and Ana are now friends"
    );
    assert_eq!(
        String::from(FriendError::NotFriends),
        "that user is not on your friends list"
    );
}

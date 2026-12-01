use tracing::warn;

use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::signal::{ErrorCode, SignalMessage};

use super::state::Account;
use super::{DEV_NAME, Hub, Rejection, rejected};
use crate::auth::{constant_time_eq, token_hash};

impl Hub {
    pub(super) async fn authenticate(
        &self,
        message: Option<SignalMessage>,
    ) -> Result<Account, Rejection> {
        let Some(SignalMessage::Auth {
            protocol_version,
            token,
            device_pk,
        }) = message
        else {
            return Err(rejected(
                ErrorCode::Unauthorized,
                "the first message must be Auth with the session token",
            ));
        };
        if protocol_version != PROTOCOL_VERSION {
            return Err(rejected(
                ErrorCode::ProtocolVersion,
                format!(
                    "the server speaks protocol version {PROTOCOL_VERSION} and the client \
                     version {protocol_version}; update coroom"
                ),
            ));
        }
        if let Some(dev) = self.config.dev_token.as_deref()
            && constant_time_eq(&token, dev)
        {
            return Ok(Account {
                user: None,
                name: DEV_NAME.to_owned(),
                avatar: None,
                device_pk: None,
                device: DEV_NAME.to_owned(),
            });
        }
        let Some(db) = &self.db else {
            return Err(rejected(
                ErrorCode::Unauthorized,
                "invalid development token (COROOM_DEV_TOKEN)",
            ));
        };
        let session = match db.session(&token_hash(&token)).await {
            Ok(Some(session)) => session,
            Ok(None) => {
                return Err(rejected(
                    ErrorCode::Unauthorized,
                    "the session is invalid or has expired: sign in again with `coroom login`",
                ));
            }
            Err(err) => {
                warn!(error = %err, "could not read the session");
                return Err(rejected(ErrorCode::Internal, "database error"));
            }
        };
        if session.user.disabled {
            return Err(rejected(
                ErrorCode::Unauthorized,
                "your account is disabled; talk to the server administrator",
            ));
        }
        match &session.device {
            Some(device) if device.public_key == device_pk => {
                let _ = db.touch_device(device.id).await;
                Ok(Account {
                    user: Some(session.user.id),
                    name: session.user.display_name,
                    avatar: session.user.avatar,
                    device_pk: Some(device_pk),
                    device: device.name.clone(),
                })
            }
            Some(_) => Err(rejected(
                ErrorCode::Unauthorized,
                "this device is not the one linked to the token: sign in from it with \
                 `coroom login`",
            )),
            None => Err(rejected(
                ErrorCode::Unauthorized,
                "the web interface token does not open signalling: sign in with `coroom login`",
            )),
        }
    }
}

use http::Method;

use coroom_crypto::Identity;
use coroom_proto::api::{
    CreateInvitation, CreateUser, CreatedInvitation, Devices, LoginChallenge, LoginComplete,
    LoginRequest, Me, RedeemRequest, SessionToken, SetupRequest, SetupStatus, User,
    challenge_message,
};
use coroom_proto::hex;

use super::{ApiClient, protocol};
use crate::TransportError;

impl ApiClient {
    pub async fn setup_status(&self) -> Result<SetupStatus, TransportError> {
        self.json(Method::GET, "/setup", None::<&()>).await
    }

    pub async fn setup(&self, username: &str, password: &str) -> Result<User, TransportError> {
        let request = SetupRequest {
            username: username.to_owned(),
            password: password.to_owned(),
            display_name: None,
        };
        self.json(Method::POST, "/setup", Some(&request)).await
    }

    pub async fn login(
        &self,
        username: &str,
        password: &str,
        identity: &Identity,
        device_name: &str,
    ) -> Result<SessionToken, TransportError> {
        let request = LoginRequest {
            username: username.to_owned(),
            password: password.to_owned(),
            public_key: Some(hex::encode(&identity.public_key())),
            device_name: Some(device_name.to_owned()),
        };
        let challenge: LoginChallenge = self
            .json(Method::POST, "/auth/login", Some(&request))
            .await?;
        if !challenge.server_host.eq_ignore_ascii_case(&self.url.host) {
            return Err(protocol(format!(
                "the server presents itself as \"{}\" but the URL is for \"{}\"; use the URL with \
                 its public name (COROOM_PUBLIC_HOST)",
                challenge.server_host, self.url.host
            )));
        }
        let bytes = hex::decode(&challenge.challenge)
            .filter(|bytes| bytes.len() == 32)
            .ok_or_else(|| protocol("invalid device challenge"))?;
        let signature = identity.sign(&challenge_message(&challenge.server_host, &bytes));
        let complete = LoginComplete {
            challenge_id: challenge.challenge_id,
            signature: hex::encode(&signature),
        };
        self.json(Method::POST, "/auth/login/complete", Some(&complete))
            .await
    }

    pub async fn logout(&self) -> Result<(), TransportError> {
        self.json::<serde_json::Value>(Method::POST, "/auth/logout", None::<&()>)
            .await
            .map(|_| ())
    }

    pub async fn me(&self) -> Result<Me, TransportError> {
        self.json(Method::GET, "/me", None::<&()>).await
    }

    pub async fn devices(&self) -> Result<Devices, TransportError> {
        self.json(Method::GET, "/me/devices", None::<&()>).await
    }

    pub async fn delete_device(&self, device_id: u64) -> Result<(), TransportError> {
        let _: serde_json::Value = self
            .json(
                Method::DELETE,
                &format!("/me/devices/{device_id}"),
                None::<&()>,
            )
            .await?;
        Ok(())
    }

    pub async fn redeem_invitation(
        &self,
        code: &str,
        username: &str,
        password: &str,
        display_name: Option<&str>,
    ) -> Result<User, TransportError> {
        let request = RedeemRequest {
            code: code.to_owned(),
            username: username.to_owned(),
            password: password.to_owned(),
            display_name: display_name.map(str::to_owned),
        };
        self.json(Method::POST, "/invitations/redeem", Some(&request))
            .await
    }

    pub async fn create_user(&self, user: &CreateUser) -> Result<User, TransportError> {
        self.json(Method::POST, "/admin/users", Some(user)).await
    }

    pub async fn create_invitation(
        &self,
        invitation: &CreateInvitation,
    ) -> Result<CreatedInvitation, TransportError> {
        self.json(Method::POST, "/admin/invitations", Some(invitation))
            .await
    }

    pub async fn admin_login(
        &self,
        username: &str,
        password: &str,
    ) -> Result<SessionToken, TransportError> {
        let request = LoginRequest {
            username: username.to_owned(),
            password: password.to_owned(),
            public_key: None,
            device_name: None,
        };
        self.json(Method::POST, "/auth/login", Some(&request)).await
    }
}

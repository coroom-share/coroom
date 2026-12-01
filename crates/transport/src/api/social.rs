use http::Method;

use coroom_proto::api::{
    API_PREFIX, AVATAR_CONTENT_TYPE, AddFriend, AddFriendResult, Friends, Usage, User, avatar_path,
};

use super::{ApiClient, protocol, success};
use crate::TransportError;

impl ApiClient {
    pub async fn friends(&self) -> Result<Friends, TransportError> {
        self.json(Method::GET, "/friends", None::<&()>).await
    }

    pub async fn add_friend(&self, username: &str) -> Result<AddFriendResult, TransportError> {
        let request = AddFriend {
            username: username.to_owned(),
        };
        self.json(Method::POST, "/friends/requests", Some(&request))
            .await
    }

    pub async fn accept_friend(&self, request_id: u64) -> Result<AddFriendResult, TransportError> {
        self.json(
            Method::POST,
            &format!("/friends/requests/{request_id}/accept"),
            None::<&()>,
        )
        .await
    }

    pub async fn decline_friend(&self, request_id: u64) -> Result<(), TransportError> {
        self.json::<serde_json::Value>(
            Method::DELETE,
            &format!("/friends/requests/{request_id}"),
            None::<&()>,
        )
        .await
        .map(|_| ())
    }

    pub async fn remove_friend(&self, user_id: u64) -> Result<(), TransportError> {
        self.json::<serde_json::Value>(Method::DELETE, &format!("/friends/{user_id}"), None::<&()>)
            .await
            .map(|_| ())
    }

    pub async fn usage(&self) -> Result<Usage, TransportError> {
        self.json(Method::GET, "/usage", None::<&()>).await
    }

    pub async fn set_avatar(&self, png: Vec<u8>) -> Result<User, TransportError> {
        let response = self
            .send(
                Method::PUT,
                &format!("{API_PREFIX}/me/avatar"),
                Some((png, AVATAR_CONTENT_TYPE)),
            )
            .await?;
        serde_json::from_slice(&success(response)?.body)
            .map_err(|err| protocol(format!("invalid JSON response: {err}")))
    }

    pub async fn delete_avatar(&self) -> Result<User, TransportError> {
        self.json(Method::DELETE, "/me/avatar", None::<&()>).await
    }

    pub async fn avatar(&self, user_id: u64) -> Result<Option<Vec<u8>>, TransportError> {
        let response = self.raw(Method::GET, &avatar_path(user_id), None).await?;
        match success(response) {
            Ok(response) => Ok(Some(response.body.to_vec())),
            Err(TransportError::Api { status: 404, .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }
}

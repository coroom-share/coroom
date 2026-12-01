use coroom_transport::TransportError;
use coroom_transport::api::{ApiClient, ServerProbe};
use coroom_transport::proto::api::{Devices, Friends, Usage};

use super::{AccountError, FriendChange, FriendError, Session, api_error, runtime};

pub fn list_friends(session: &Session) -> Result<Friends, AccountError> {
    let api = session.api()?;
    Ok(runtime()?.block_on(api.friends())?)
}

pub fn request_friend(session: &Session, name: &str) -> Result<FriendChange, FriendError> {
    let api = session.api()?;
    let result = runtime()?.block_on(api.add_friend(name.trim()))?;
    let name = result.user.display_name;
    Ok(if result.accepted {
        FriendChange::Befriended(name)
    } else {
        FriendChange::Requested(name)
    })
}

pub fn accept_request(session: &Session, request: u64) -> Result<FriendChange, FriendError> {
    let api = session.api()?;
    let result = runtime()?.block_on(api.accept_friend(request))?;
    Ok(FriendChange::Befriended(result.user.display_name))
}

pub fn decline_request(session: &Session, request: u64) -> Result<FriendChange, FriendError> {
    let api = session.api()?;
    runtime()?.block_on(api.decline_friend(request))?;
    Ok(FriendChange::Withdrawn)
}

pub fn remove_friend(session: &Session, user: u64) -> Result<FriendChange, FriendError> {
    let api = session.api()?;
    runtime()?.block_on(api.remove_friend(user))?;
    Ok(FriendChange::Removed)
}

pub fn devices(session: &Session) -> Result<Devices, AccountError> {
    let api = session.api()?;
    Ok(runtime()?.block_on(api.devices())?)
}

pub fn revoke_device(session: &Session, device: u64) -> Result<(), AccountError> {
    let api = session.api()?;
    match runtime()?.block_on(api.delete_device(device)) {
        Err(TransportError::Api { code, .. }) if code == "device_not_found" => Ok(()),
        other => Ok(other?),
    }
}

pub fn usage(session: &Session) -> Result<Usage, String> {
    let api = session.api()?;
    runtime()?.block_on(api.usage()).map_err(api_error)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvatarChangeError {
    TooManyChanges,
    Other(String),
}

impl From<TransportError> for AvatarChangeError {
    fn from(err: TransportError) -> Self {
        match err {
            TransportError::Api { code, .. } if code == "too_many_requests" => {
                AvatarChangeError::TooManyChanges
            }
            other => AvatarChangeError::Other(api_error(other)),
        }
    }
}

pub fn upload_avatar(session: &Session, png: Vec<u8>) -> Result<Option<u64>, AvatarChangeError> {
    let api = session.api().map_err(AvatarChangeError::Other)?;
    let user = runtime()
        .map_err(AvatarChangeError::Other)?
        .block_on(api.set_avatar(png))?;
    Ok(user.avatar)
}

pub fn remove_avatar(session: &Session) -> Result<(), AvatarChangeError> {
    let api = session.api().map_err(AvatarChangeError::Other)?;
    runtime()
        .map_err(AvatarChangeError::Other)?
        .block_on(api.delete_avatar())?;
    Ok(())
}

pub fn download_avatars(
    session: &Session,
    users: &[u64],
    mut each: impl FnMut(u64, Result<Option<Vec<u8>>, String>),
) -> Result<(), String> {
    let api = session.api()?;
    let runtime = runtime()?;
    for user in users {
        each(
            *user,
            runtime.block_on(api.avatar(*user)).map_err(api_error),
        );
    }
    Ok(())
}

pub fn probe_server(url: &str, tcp_port: Option<u16>) -> Result<ServerProbe, AccountError> {
    Ok(runtime()?.block_on(ApiClient::probe(url, tcp_port))?)
}

pub fn friend_id(session: &Session, name: &str) -> Result<u64, String> {
    let api = session.api()?;
    let list = runtime()?.block_on(api.friends()).map_err(api_error)?;
    list.friends
        .iter()
        .find(|friend| friend.username.eq_ignore_ascii_case(name.trim()))
        .map(|friend| friend.id)
        .ok_or_else(|| format!("\"{name}\" is not your friend (`coroom friends add {name}`)"))
}

use coroom_transport::api::ApiClient;

use super::client::{client_key, forget_client, keep_client};
use super::{
    AccountError, AccountStorage, Credentials, ServerOptions, Session, normalize_fingerprint,
    runtime, trust_for,
};

pub fn session(storage: &dyn AccountStorage, options: &ServerOptions) -> Result<Session, String> {
    let server = storage.server(options.server.as_deref())?;
    let credentials = storage.load(&server)?.ok_or_else(|| {
        format!("you are not signed in to {server}: use `coroom login --server {server}`")
    })?;
    let fingerprint = options
        .trust_fingerprint
        .clone()
        .or_else(|| credentials.trust_fingerprint.clone());
    let trust = trust_for(fingerprint.as_deref())?;
    let mut credentials = credentials;
    if let Some(port) = options.tcp_port {
        credentials.tcp_port = Some(port);
    }
    Ok(Session { credentials, trust })
}

pub fn logout(storage: &dyn AccountStorage, options: &ServerOptions) -> Result<String, String> {
    let server = storage.server(options.server.as_deref())?;
    let revoked = match session(storage, options) {
        Ok(session) => {
            let api = session.api()?;
            runtime()?.block_on(api.logout()).is_ok()
        }
        Err(_) => false,
    };
    forget_client(&server);
    storage.delete(&server)?;
    Ok(if revoked {
        format!("Signed out of {server}.")
    } else {
        format!("Credentials for {server} deleted (the server did not confirm the sign-out).")
    })
}

#[derive(Debug, Clone)]
pub struct SignedIn {
    pub credentials: Credentials,
    pub device: String,
    pub fingerprint: String,
    pub place: String,
    pub saved: String,
    pub avatar: Option<u64>,
}

pub fn sign_in(
    storage: &dyn AccountStorage,
    options: &ServerOptions,
    username: &str,
    password: &str,
    device: &str,
    invitation: Option<(&str, Option<&str>)>,
) -> Result<SignedIn, AccountError> {
    let server = storage.server(options.server.as_deref())?;
    let trust = trust_for(options.trust_fingerprint.as_deref())?;
    let (identity, place) = storage.load_identity()?;
    let runtime = runtime()?;
    let mut api = ApiClient::new(&server, trust.clone())?;
    if let Some(port) = options.tcp_port {
        api = api.with_tcp_port(port);
    }
    if let Some((code, display_name)) = invitation {
        runtime.block_on(api.redeem_invitation(
            code.trim(),
            username.trim(),
            password,
            display_name,
        ))?;
    }
    let token = runtime.block_on(api.login(username.trim(), password, &identity, device))?;
    let avatar = token.user.avatar;
    let credentials = Credentials {
        server: server.clone(),
        username: token.user.username.clone(),
        display_name: token.user.display_name.clone(),
        user_id: token.user.id,
        token: token.token,
        expires_at: token.expires_at,
        trust_fingerprint: options
            .trust_fingerprint
            .as_deref()
            .map(normalize_fingerprint)
            .transpose()?,
        tcp_port: options.tcp_port,
    };
    keep_client(
        client_key(&credentials, &trust),
        api.with_token(&credentials.token),
    );
    let saved = storage.save(&credentials)?;
    Ok(SignedIn {
        credentials,
        device: device.to_owned(),
        fingerprint: identity.fingerprint(),
        place,
        saved,
        avatar,
    })
}

pub fn resume(
    storage: &dyn AccountStorage,
    options: &ServerOptions,
) -> Result<(Session, SignedIn), AccountError> {
    let session = session(storage, options)?;
    let (identity, place) = storage.load_identity()?;
    let api = session.api()?;
    let me = runtime()?.block_on(api.me())?;
    let signed = SignedIn {
        credentials: Credentials {
            username: me.user.username.clone(),
            display_name: me.user.display_name.clone(),
            ..session.credentials.clone()
        },
        device: me.device.map(|device| device.name).unwrap_or_default(),
        fingerprint: identity.fingerprint(),
        place,
        saved: String::new(),
        avatar: me.user.avatar,
    };
    Ok((session, signed))
}

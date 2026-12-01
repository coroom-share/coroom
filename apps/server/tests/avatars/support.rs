use coroom_transport::TransportError;
use coroom_transport::api::ApiClient;
use coroom_transport::crypto::Identity;
use coroom_transport::proto::api::SessionToken;
use http::{Method, StatusCode};

use crate::common::Running;

pub struct Account {
    pub identity: Identity,
    pub session: SessionToken,
    pub api: ApiClient,
}

impl Account {
    pub async fn new(server: &Running, admin: &ApiClient, name: &str) -> Self {
        let (identity, session) = server.user(admin, name).await;
        let api = server.api_with(&session.token);
        Self {
            identity,
            session,
            api,
        }
    }

    pub fn id(&self) -> u64 {
        self.session.user.id
    }
}

pub fn png(side: u32, seed: u8) -> Vec<u8> {
    let data: Vec<u8> = (0..side * side)
        .flat_map(|i| {
            let x = (i % side) as u8;
            let y = (i / side) as u8;
            [x.wrapping_add(seed), y, seed.wrapping_mul(3)]
        })
        .collect();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side, side);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&data).expect("pixels");
    writer.finish().expect("finish");
    out
}

pub fn api_code<T: std::fmt::Debug>(result: Result<T, TransportError>) -> (u16, String) {
    match result {
        Err(TransportError::Api { status, code, .. }) => (status, code),
        other => panic!("expected an API error: {other:?}"),
    }
}

pub async fn call(
    api: &ApiClient,
    method: Method,
    path: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let body = body.map(|value| serde_json::to_vec(&value).expect("JSON"));
    let response = api.raw(method, path, body).await.expect("response");
    let value = if response.body.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&response.body).expect("JSON")
    };
    (response.status, value)
}

pub async fn put_raw(api: &ApiClient, body: Vec<u8>) -> u16 {
    api.raw(Method::PUT, "/me/avatar", Some(body))
        .await
        .expect("response")
        .status
        .as_u16()
}

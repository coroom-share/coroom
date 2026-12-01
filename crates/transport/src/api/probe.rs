use http::Method;
use serde_json::Value;

use super::{ApiClient, ServerProbe, protocol};
use crate::TransportError;
use crate::tls::ServerTrust;

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

impl ApiClient {
    pub async fn probe(
        server_url: &str,
        tcp_port: Option<u16>,
    ) -> Result<ServerProbe, TransportError> {
        let (trust, inspection) = ServerTrust::inspect();
        let mut client = ApiClient::new(server_url, trust)?;
        if let Some(port) = tcp_port {
            client = client.with_tcp_port(port);
        }
        let get = |path: &'static str| {
            let client = &client;
            async move {
                let response = client.send(Method::GET, path, None).await?;
                if !response.status.is_success() {
                    return Err(protocol(format!(
                        "{path}: the server answered {}",
                        response.status
                    )));
                }
                let value: Value = serde_json::from_slice(&response.body)
                    .map_err(|err| protocol(format!("{path}: invalid JSON: {err}")))?;
                Ok::<_, TransportError>((value, response.http3))
            }
        };
        let (version, http3) = get("/version").await?;
        let health = get("/health").await.ok().map(|(health, _)| health);
        let certificate = inspection
            .certificate()
            .ok_or_else(|| protocol("the server presented no certificate"))?;
        Ok(ServerProbe {
            name: text(&version, "name"),
            version: text(&version, "version"),
            protocol: version
                .get("protocol")
                .and_then(Value::as_u64)
                .and_then(|value| u16::try_from(value).ok())
                .unwrap_or_default(),
            http3,
            udp_reachable: health
                .as_ref()
                .and_then(|health| health.get("udp_reachable"))
                .and_then(Value::as_bool),
            fingerprint: certificate.fingerprint,
            untrusted: certificate.untrusted,
        })
    }
}

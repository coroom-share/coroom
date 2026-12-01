use std::fmt;
use std::net::{Ipv4Addr, SocketAddrV4};

use tokio::time::Instant;

use super::http::exchange;
use super::{Control, DESCRIPTION, HttpResponse, request_bytes, xml_text};

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn soap_request(control: &Control, action: &str, args: &[(&str, String)]) -> Vec<u8> {
    let arguments: String = args
        .iter()
        .map(|(name, value)| format!("<{name}>{}</{name}>", escape_xml(value)))
        .collect();
    let body = format!(
        "<?xml version=\"1.0\"?>\
         <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>\
         <u:{action} xmlns:u=\"{}\">{arguments}</u:{action}></s:Body></s:Envelope>",
        control.service
    );
    let soap_action = format!("\"{}#{action}\"", control.service);
    request_bytes(
        "POST",
        &control.url,
        &[
            ("Content-Type", "text/xml; charset=\"utf-8\""),
            ("SOAPACTION", soap_action.as_str()),
        ],
        body.as_bytes(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoapError {
    pub code: Option<u16>,
    pub text: String,
}

impl fmt::Display for SoapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(f, "{} (UPnP code {code})", self.text),
            None => f.write_str(&self.text),
        }
    }
}

pub fn soap_result(response: &HttpResponse) -> Result<&str, SoapError> {
    if response.status == 200 {
        return Ok(&response.body);
    }
    let code = xml_text(&response.body, "errorCode").and_then(|code| code.parse().ok());
    let description = xml_text(&response.body, "errorDescription")
        .filter(|text| !text.is_empty())
        .map(str::to_owned);
    let text = match (code, description) {
        (Some(718), _) => "the external port is already mapped to another host".to_owned(),
        (Some(725), _) => "the router only supports permanent mappings".to_owned(),
        (Some(729), _) => "the port is managed by another router mechanism".to_owned(),
        (Some(606), _) | (Some(501), None) => "the router does not allow opening ports".to_owned(),
        (_, Some(description)) => description,
        (_, None) => format!("HTTP {}", response.status),
    };
    Err(SoapError { code, text })
}

pub(super) fn mapping_args(
    internal: SocketAddrV4,
    external: u16,
    lease_s: u32,
) -> Vec<(&'static str, String)> {
    vec![
        ("NewRemoteHost", String::new()),
        ("NewExternalPort", external.to_string()),
        ("NewProtocol", "UDP".to_owned()),
        ("NewInternalPort", internal.port().to_string()),
        ("NewInternalClient", internal.ip().to_string()),
        ("NewEnabled", "1".to_owned()),
        ("NewPortMappingDescription", DESCRIPTION.to_owned()),
        ("NewLeaseDuration", lease_s.to_string()),
    ]
}

pub(super) async fn external_ip(control: &Control, deadline: Instant) -> Result<Ipv4Addr, String> {
    let request = soap_request(control, "GetExternalIPAddress", &[]);
    let response = exchange(&control.url, &request, deadline).await?;
    let body = soap_result(&response).map_err(|err| err.to_string())?;
    let text = xml_text(body, "NewExternalIPAddress").ok_or("no NewExternalIPAddress")?;
    let ip: Ipv4Addr = text
        .parse()
        .map_err(|_| format!("invalid external address: {text}"))?;
    if ip.is_unspecified() {
        return Err("the router has no WAN connection".to_owned());
    }
    Ok(ip)
}

pub(super) async fn add_mapping(
    control: &Control,
    internal: SocketAddrV4,
    external: u16,
    lease_s: u32,
    deadline: Instant,
) -> Result<(), SoapError> {
    let request = soap_request(
        control,
        "AddPortMapping",
        &mapping_args(internal, external, lease_s),
    );
    let response = exchange(&control.url, &request, deadline)
        .await
        .map_err(|text| SoapError { code: None, text })?;
    soap_result(&response).map(|_| ())
}

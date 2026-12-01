use std::net::SocketAddrV4;

use super::{SERVICES, Url};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub url: Url,
    pub service: String,
}

pub fn search_request(target: SocketAddrV4) -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: {target}\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\n\
         ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\r\n"
    )
}

pub fn location_from_response(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim()
            .eq_ignore_ascii_case("location")
            .then(|| value.trim().to_owned())
    })
}

pub fn xml_text<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim())
}

fn service_blocks(xml: &str) -> impl Iterator<Item = &str> {
    xml.split("<service>")
        .skip(1)
        .filter_map(|block| block.split("</service>").next())
}

pub fn control_from_description(xml: &str, location: &Url) -> Result<Control, String> {
    let base = match xml_text(xml, "URLBase").filter(|base| !base.is_empty()) {
        Some(base) => Url::parse(base).unwrap_or_else(|_| location.clone()),
        None => location.clone(),
    };
    let mut found: Option<(usize, Control)> = None;
    for block in service_blocks(xml) {
        let Some(service) = xml_text(block, "serviceType") else {
            continue;
        };
        let Some(rank) = SERVICES.iter().position(|known| *known == service) else {
            continue;
        };
        let Some(control_url) = xml_text(block, "controlURL") else {
            continue;
        };
        if found.as_ref().is_none_or(|(best, _)| rank < *best) {
            found = Some((
                rank,
                Control {
                    url: base.join(control_url)?,
                    service: service.to_owned(),
                },
            ));
        }
    }
    found.map(|(_, control)| control).ok_or_else(|| {
        "the router announces neither WANIPConnection nor WANPPPConnection".to_owned()
    })
}

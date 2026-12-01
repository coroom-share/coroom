use std::net::{Ipv4Addr, SocketAddrV4};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use super::{EXTERNAL, TIMEOUT, udp_server, v4};

pub(super) type Actions = mpsc::UnboundedReceiver<(String, String)>;

const DESCRIPTION: &str = "<?xml version=\"1.0\"?><root><device><deviceList><device><serviceList>\
     <service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>\
     <controlURL>/ctl/IPConn</controlURL></service></serviceList></device>\
     </deviceList></device></root>";

const CONFLICT: &str = "<s:Envelope><s:Body><s:Fault><detail><UPnPError>\
     <errorCode>718</errorCode><errorDescription>ConflictInMappingEntry\
     </errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>";

async fn read_request(stream: &mut TcpStream) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk).await.unwrap_or(0);
        if n == 0 {
            return String::from_utf8_lossy(&buf).into_owned();
        }
        buf.extend_from_slice(&chunk[..n]);
        let text = String::from_utf8_lossy(&buf).into_owned();
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text[..end]
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.trim()
                        .eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap_or(0);
            if buf.len() >= end + 4 + length {
                return text;
            }
        }
    }
}

fn answer(path: &str, action: Option<&str>, adds: &mut u32) -> (&'static str, String) {
    let empty =
        |action: &str| format!("<s:Envelope><s:Body><u:{action}Response/></s:Body></s:Envelope>");
    match (path, action) {
        ("/rootDesc.xml", None) => ("200 OK", DESCRIPTION.to_owned()),
        ("/ctl/IPConn", Some("GetExternalIPAddress")) => (
            "200 OK",
            format!(
                "<s:Envelope><s:Body><u:GetExternalIPAddressResponse>\
                 <NewExternalIPAddress>{EXTERNAL}</NewExternalIPAddress>\
                 </u:GetExternalIPAddressResponse></s:Body></s:Envelope>"
            ),
        ),
        ("/ctl/IPConn", Some("AddPortMapping")) => {
            *adds += 1;
            if *adds == 1 {
                ("500 Internal Server Error", CONFLICT.to_owned())
            } else {
                ("200 OK", empty("AddPortMapping"))
            }
        }
        ("/ctl/IPConn", Some("DeletePortMapping")) => ("200 OK", empty("DeletePortMapping")),
        _ => ("404 Not Found", String::new()),
    }
}

pub(super) async fn upnp_server() -> (SocketAddrV4, Actions) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("router HTTP");
    let http = v4(listener.local_addr().expect("address"));
    let (log, actions) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut adds = 0;
        while let Ok((mut stream, _)) = listener.accept().await {
            let request = read_request(&mut stream).await;
            let path = request.split_whitespace().nth(1).unwrap_or("").to_owned();
            let action = request
                .lines()
                .find_map(|line| line.strip_prefix("SOAPACTION: "))
                .and_then(|value| value.split('#').nth(1))
                .map(|value| value.trim_matches('"').to_owned());
            let body = request
                .split_once("\r\n\r\n")
                .map(|(_, body)| body.to_owned())
                .unwrap_or_default();
            let (status, payload) = answer(&path, action.as_deref(), &mut adds);
            if let Some(action) = action {
                let _ = log.send((action, body));
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                payload.len()
            );
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });
    let (ssdp, _) = udp_server(move |request| {
        let text = String::from_utf8_lossy(request);
        text.starts_with("M-SEARCH").then(|| {
            format!(
                "HTTP/1.1 200 OK\r\nST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\
                 LOCATION: http://{http}/rootDesc.xml\r\n\r\n"
            )
            .into_bytes()
        })
    })
    .await;
    (ssdp, actions)
}

pub(super) async fn next_action(actions: &mut Actions) -> (String, String) {
    tokio::time::timeout(TIMEOUT, actions.recv())
        .await
        .expect("action in time")
        .expect("action")
}

use std::net::{Ipv4Addr, SocketAddrV4};

use super::http::parse_http;
use super::soap::{mapping_args, soap_result};
use super::{
    Control, HttpResponse, SSDP_MULTICAST, Url, control_from_description, location_from_response,
    search_request, soap_request, xml_text,
};

#[test]
fn urls_are_parsed_and_joined() {
    let url = Url::parse("http://192.168.1.1:5000/rootDesc.xml").expect("url");
    assert_eq!(url.host, "192.168.1.1");
    assert_eq!(url.port, 5000);
    assert_eq!(url.path, "/rootDesc.xml");
    assert_eq!(Url::parse("http://router.lan").expect("url").port, 80);
    assert_eq!(Url::parse("http://router.lan").expect("url").path, "/");
    assert!(Url::parse("https://x/").is_err());
    assert_eq!(
        url.join("/ctl/IPConn").expect("absolute").to_string(),
        "http://192.168.1.1:5000/ctl/IPConn"
    );
    assert_eq!(
        url.join("ctl/IPConn").expect("relative").path,
        "/ctl/IPConn"
    );
    assert_eq!(
        url.join("http://192.168.1.1:49000/upnp/control")
            .expect("other")
            .port,
        49000
    );
}

#[test]
fn the_control_url_comes_from_the_best_service() {
    let xml = r#"<?xml version="1.0"?><root><URLBase>http://192.168.1.1:5000/</URLBase>
        <device><serviceList><service>
          <serviceType>urn:schemas-upnp-org:service:Layer3Forwarding:1</serviceType>
          <controlURL>/ctl/L3F</controlURL></service></serviceList>
        <deviceList><device><deviceList><device><serviceList>
          <service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>
            <controlURL>/ctl/IPConn1</controlURL></service>
          <service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:2</serviceType>
            <controlURL>ctl/IPConn2</controlURL></service>
        </serviceList></device></deviceList></device></deviceList></device></root>"#;
    let location = Url::parse("http://192.168.1.1:5000/rootDesc.xml").expect("url");
    let control = control_from_description(xml, &location).expect("control");
    assert_eq!(
        control.service,
        "urn:schemas-upnp-org:service:WANIPConnection:2"
    );
    assert_eq!(
        control.url.to_string(),
        "http://192.168.1.1:5000/ctl/IPConn2"
    );
    assert!(control_from_description("<root></root>", &location).is_err());
}

#[test]
fn ssdp_and_http_are_parsed() {
    let response = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nST: urn:x\r\n\
                    Location: http://192.168.1.1:5000/rootDesc.xml\r\n\r\n";
    assert_eq!(
        location_from_response(response).as_deref(),
        Some("http://192.168.1.1:5000/rootDesc.xml")
    );
    assert!(
        search_request(SSDP_MULTICAST)
            .starts_with("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\n")
    );

    let full = b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 5\r\n\r\nhello";
    let parsed = parse_http(full, false).expect("ok").expect("complete");
    assert_eq!((parsed.status, parsed.body.as_str()), (500, "hello"));
    assert!(
        parse_http(&full[..full.len() - 1], false)
            .expect("ok")
            .is_none()
    );
    assert!(parse_http(&full[..full.len() - 1], true).is_err());
    let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;ext\r\nde\r\n0\r\n\r\n";
    assert_eq!(
        parse_http(chunked, false)
            .expect("ok")
            .expect("complete")
            .body,
        "abcde"
    );
    let until_close = b"HTTP/1.1 200 OK\r\n\r\n<x/>";
    assert!(parse_http(until_close, false).expect("ok").is_none());
    assert_eq!(
        parse_http(until_close, true)
            .expect("ok")
            .expect("end")
            .body,
        "<x/>"
    );
}

#[test]
fn soap_requests_and_errors() {
    let control = Control {
        url: Url::parse("http://192.168.1.1:5000/ctl/IPConn").expect("url"),
        service: "urn:schemas-upnp-org:service:WANIPConnection:1".to_owned(),
    };
    let request = soap_request(
        &control,
        "AddPortMapping",
        &mapping_args(
            SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 10), 47_000),
            47_000,
            7200,
        ),
    );
    let text = String::from_utf8(request).expect("utf8");
    assert!(text.starts_with("POST /ctl/IPConn HTTP/1.1\r\nHOST: 192.168.1.1:5000\r\n"));
    assert!(text.contains(
        "SOAPACTION: \"urn:schemas-upnp-org:service:WANIPConnection:1#AddPortMapping\"\r\n"
    ));
    assert!(text.contains("<NewInternalClient>192.168.1.10</NewInternalClient>"));
    assert!(text.contains("<NewLeaseDuration>7200</NewLeaseDuration>"));
    let conflict = HttpResponse {
        status: 500,
        body: "<s:Fault><detail><UPnPError><errorCode>718</errorCode>\
               <errorDescription>ConflictInMappingEntry</errorDescription></UPnPError></detail></s:Fault>"
            .to_owned(),
    };
    let err = soap_result(&conflict).expect_err("error");
    assert_eq!(err.code, Some(718));
    assert!(err.to_string().contains("already mapped"));
    let ok = HttpResponse {
        status: 200,
        body: "<NewExternalIPAddress>203.0.113.9</NewExternalIPAddress>".to_owned(),
    };
    assert_eq!(
        xml_text(soap_result(&ok).expect("ok"), "NewExternalIPAddress"),
        Some("203.0.113.9")
    );
}

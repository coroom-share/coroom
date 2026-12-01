use std::net::ToSocketAddrs;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::Instant;

use super::{MAX_RESPONSE, Url};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

pub fn request_bytes(method: &str, url: &Url, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "{method} {} HTTP/1.1\r\nHOST: {}\r\n",
        url.path,
        url.authority()
    );
    for (name, value) in headers {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\nUser-Agent: coroom\r\n\r\n",
        body.len()
    ));
    let mut bytes = out.into_bytes();
    bytes.extend_from_slice(body);
    bytes
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

pub fn parse_http(buf: &[u8], eof: bool) -> Result<Option<HttpResponse>, String> {
    let Some(end) = find(buf, b"\r\n\r\n") else {
        return if eof {
            Err("incomplete HTTP response".to_owned())
        } else {
            Ok(None)
        };
    };
    let head = std::str::from_utf8(&buf[..end]).map_err(|_| "invalid HTTP headers")?;
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| "invalid HTTP status line".to_owned())?;
    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    for (name, value) in lines.filter_map(|line| line.split_once(':')) {
        let name = name.trim().to_ascii_lowercase();
        if name == "content-length" {
            content_length = value.trim().parse().ok();
        } else if name == "transfer-encoding" {
            chunked = value.to_ascii_lowercase().contains("chunked");
        }
    }
    let body = &buf[end + 4..];
    let body: Vec<u8> = if chunked {
        match decode_chunked(body)? {
            Some(decoded) => decoded,
            None if eof => return Err("incomplete chunked HTTP response".to_owned()),
            None => return Ok(None),
        }
    } else if let Some(length) = content_length {
        if body.len() >= length {
            body[..length].to_vec()
        } else if eof {
            return Err("incomplete HTTP body".to_owned());
        } else {
            return Ok(None);
        }
    } else if eof {
        body.to_vec()
    } else {
        return Ok(None);
    };
    Ok(Some(HttpResponse {
        status,
        body: String::from_utf8_lossy(&body).into_owned(),
    }))
}

fn decode_chunked(mut body: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let mut out = Vec::new();
    loop {
        let Some(line_end) = find(body, b"\r\n") else {
            return Ok(None);
        };
        let size_text = std::str::from_utf8(&body[..line_end]).map_err(|_| "invalid chunk")?;
        let size_text = size_text.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16).map_err(|_| "invalid chunk size")?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Ok(Some(out));
        }
        if body.len() < size + 2 {
            return Ok(None);
        }
        out.extend_from_slice(&body[..size]);
        body = &body[size + 2..];
    }
}

fn accumulate(buf: &mut Vec<u8>, chunk: &[u8]) -> Result<Option<HttpResponse>, String> {
    buf.extend_from_slice(chunk);
    if buf.len() > MAX_RESPONSE {
        return Err("response too large".to_owned());
    }
    parse_http(buf, chunk.is_empty())
}

pub(super) async fn exchange(
    url: &Url,
    request: &[u8],
    deadline: Instant,
) -> Result<HttpResponse, String> {
    let connect = TcpStream::connect((url.host.as_str(), url.port));
    let mut stream = tokio::time::timeout_at(deadline, connect)
        .await
        .map_err(|_| format!("no connection to {} in time", url.authority()))?
        .map_err(|err| format!("{}: {err}", url.authority()))?;
    tokio::time::timeout_at(deadline, stream.write_all(request))
        .await
        .map_err(|_| "could not send the request in time".to_owned())?
        .map_err(|err| err.to_string())?;
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    loop {
        let read = tokio::time::timeout_at(deadline, stream.read(&mut chunk))
            .await
            .map_err(|_| "the router did not answer in time".to_owned())?
            .map_err(|err| err.to_string())?;
        if let Some(response) = accumulate(&mut buf, &chunk[..read])? {
            return Ok(response);
        }
    }
}

pub(super) fn exchange_blocking(
    url: &Url,
    request: &[u8],
    timeout: Duration,
) -> Result<HttpResponse, String> {
    use std::io::{Read, Write};
    let addr = (url.host.as_str(), url.port)
        .to_socket_addrs()
        .map_err(|err| err.to_string())?
        .next()
        .ok_or_else(|| format!("{} does not resolve", url.host))?;
    let mut stream =
        std::net::TcpStream::connect_timeout(&addr, timeout).map_err(|err| err.to_string())?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|err| err.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|err| err.to_string())?;
    stream.write_all(request).map_err(|err| err.to_string())?;
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    loop {
        let read = stream.read(&mut chunk).map_err(|err| err.to_string())?;
        if let Some(response) = accumulate(&mut buf, &chunk[..read])? {
            return Ok(response);
        }
    }
}

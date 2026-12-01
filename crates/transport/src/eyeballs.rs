use std::collections::HashMap;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{LazyLock, Mutex, OnceLock};
use std::task::Poll;
use std::time::Duration;

use crate::TransportError;

pub(crate) const ATTEMPT_DELAY: Duration = Duration::from_millis(250);

pub(crate) type Attempt<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, TransportError>> + Send + 'a>>;

pub(crate) fn interleave(addrs: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let Some(first) = addrs.first().copied() else {
        return addrs;
    };
    let (mut same, mut other): (Vec<_>, Vec<_>) = addrs
        .into_iter()
        .partition(|addr| addr.is_ipv6() == first.is_ipv6());
    same.reverse();
    other.reverse();
    let mut out = Vec::with_capacity(same.len() + other.len());
    loop {
        match (same.pop(), other.pop()) {
            (None, None) => return out,
            (a, b) => out.extend(a.into_iter().chain(b)),
        }
    }
}

static WINNERS: LazyLock<Mutex<HashMap<(String, u16), IpAddr>>> = LazyLock::new(Mutex::default);

static WINNERS_FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn remember_addresses_in(path: PathBuf) {
    let loaded = std::fs::read_to_string(&path)
        .map(|text| parse_winners(&text))
        .unwrap_or_default();
    if WINNERS_FILE.set(path).is_ok()
        && let Ok(mut winners) = WINNERS.lock()
    {
        for (key, ip) in loaded {
            winners.entry(key).or_insert(ip);
        }
    }
}

fn parse_winners(text: &str) -> Vec<((String, u16), IpAddr)> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let host = fields.next()?.to_owned();
            let port = fields.next()?.parse().ok()?;
            let ip = fields.next()?.parse().ok()?;
            Some(((host, port), ip))
        })
        .collect()
}

fn store_winners(path: &Path, winners: &HashMap<(String, u16), IpAddr>) -> std::io::Result<()> {
    let mut text = String::new();
    for ((host, port), ip) in winners {
        text.push_str(&format!("{host} {port} {ip}\n"));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

fn prefer_last_winner(host: &str, mut addrs: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let Some(port) = addrs.first().map(SocketAddr::port) else {
        return addrs;
    };
    let winner = WINNERS
        .lock()
        .ok()
        .and_then(|winners| winners.get(&(host.to_owned(), port)).copied());
    if let Some(index) = winner.and_then(|ip| addrs.iter().position(|addr| addr.ip() == ip)) {
        let addr = addrs.remove(index);
        addrs.insert(0, addr);
    }
    addrs
}

fn remember_winner(host: &str, addr: SocketAddr) {
    if let Ok(mut winners) = WINNERS.lock() {
        let previous = winners.insert((host.to_owned(), addr.port()), addr.ip());
        if previous != Some(addr.ip())
            && let Some(path) = WINNERS_FILE.get()
        {
            let _ = store_winners(path, &winners);
        }
    }
}

pub(crate) async fn first_to_connect<'a, T>(
    host: &str,
    addrs: Vec<SocketAddr>,
    attempt: impl Fn(SocketAddr) -> Attempt<'a, T>,
) -> Result<T, TransportError> {
    let mut pending = interleave(prefer_last_winner(host, addrs)).into_iter();
    let mut running: Vec<(SocketAddr, Attempt<'a, T>)> = Vec::new();
    let mut last = None;
    loop {
        if running.is_empty() {
            match pending.next() {
                Some(addr) => running.push((addr, attempt(addr))),
                None => return Err(last.unwrap_or(TransportError::Unreachable)),
            }
        }
        let next = tokio::time::sleep(ATTEMPT_DELAY);
        tokio::pin!(next);
        let has_more = pending.len() > 0;
        let done = std::future::poll_fn(|cx| {
            for (index, (_, attempt)) in running.iter_mut().enumerate() {
                if let Poll::Ready(result) = attempt.as_mut().poll(cx) {
                    return Poll::Ready(Some((index, result)));
                }
            }
            if has_more && next.as_mut().poll(cx).is_ready() {
                return Poll::Ready(None);
            }
            Poll::Pending
        })
        .await;
        match done {
            Some((index, Ok(connected))) => {
                remember_winner(host, running[index].0);
                return Ok(connected);
            }
            Some((index, Err(err))) => {
                drop(running.swap_remove(index));
                last = Some(err);
                if let Some(addr) = pending.next() {
                    running.push((addr, attempt(addr)));
                }
            }
            None => {
                if let Some(addr) = pending.next() {
                    running.push((addr, attempt(addr)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

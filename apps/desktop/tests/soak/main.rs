#[path = "../common/mod.rs"]
mod common;
mod process;
mod regression;
mod session;
mod sink;

use std::time::Duration;

use common::TestServer;
use coroom_session::Session;
use regression::{MAX_GROWTH_8H, regression};

const FPS: u32 = 30;

fn env_or(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "long running: COROOM_SOAK_MINUTES (480 by default)"]
fn soak() {
    if cfg!(target_env = "gnu") && std::env::var_os("GLIBC_TUNABLES").is_none() {
        println!(
            "warning: without GLIBC_TUNABLES, allocator steps may look like a leak \
             (see docs/development/testing-desktop-media.md)"
        );
    }
    let minutes = env_or("COROOM_SOAK_MINUTES", 480);
    let interval = Duration::from_secs(env_or("COROOM_SOAK_INTERVAL_SECS", 60));
    assert!(minutes >= 3, "at least 3 minutes are needed");
    let server = TestServer::start();
    let (mut host, mut guests) = session::start(&server);
    let total = Duration::from_secs(minutes * 60);
    let samples = process::watch(&host, &guests, total, interval);
    for guest in &mut guests {
        guest.close();
    }
    host.close();
    drop(server);
    regression::verdict(minutes, &samples);
}

#[test]
fn the_regression_finds_a_leak_and_ignores_noise() {
    let leak: Vec<(f64, f64)> = (0..300)
        .map(|i| {
            let noise = if i % 2 == 0 { 2.0 } else { -2.0 } * 1_048_576.0;
            (f64::from(i), 400e6 + f64::from(i) * 102_400.0 + noise)
        })
        .collect();
    let (slope, se) = regression(&leak);
    assert!((slope - 102_400.0).abs() < 5_000.0, "{slope}");
    assert!(slope / se > 3.0);
    let flat: Vec<(f64, f64)> = (0..300)
        .map(|i| (f64::from(i), 400e6 + if i % 3 == 0 { 1e6 } else { -5e5 }))
        .collect();
    let (slope, se) = regression(&flat);
    assert!(slope.abs() * 480.0 < MAX_GROWTH_8H, "{slope} ± {se}");
}

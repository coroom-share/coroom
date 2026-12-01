#[path = "../common/mod.rs"]
mod common;
mod freezes;
mod live_changes;
mod live_resolution;
mod matrix;
mod more;
mod odd_cases;
mod policed;
mod resolution_steps;
mod server_dies;
mod sessions;
mod watch;

use std::sync::{Mutex, MutexGuard};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "needs a GPU; manual QA"]
fn qa_matrix() {
    let _serial = serial();
    matrix::run();
}

#[test]
#[ignore = "needs a GPU; manual QA"]
fn qa_live_changes() {
    let _serial = serial();
    live_changes::run();
}

#[test]
#[ignore = "needs a GPU; manual QA"]
fn qa_odd_cases() {
    let _serial = serial();
    odd_cases::run();
}

#[test]
#[ignore = "needs a GPU; manual QA"]
fn qa_more() {
    let _serial = serial();
    more::run();
}

#[test]
#[ignore = "needs a GPU; manual QA"]
fn qa_server_dies() {
    let _serial = serial();
    server_dies::run();
}

#[test]
#[ignore = "needs a GPU; manual QA, 6 minutes"]
fn qa_freezes() {
    let _serial = serial();
    freezes::run();
}

#[test]
#[ignore = "needs a GPU; manual QA"]
fn qa_live_resolution_fps() {
    let _serial = serial();
    live_resolution::run();
}

#[test]
#[ignore = "needs a GPU; manual QA"]
fn qa_policed_link() {
    let _serial = serial();
    policed::run();
}

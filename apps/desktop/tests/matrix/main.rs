#[path = "../common/mod.rs"]
mod common;
mod measure;
mod netem;
mod pictures;
mod session;

use std::sync::{Mutex, MutexGuard};

use common::TestServer;
use coroom_transport::lossy::LossyConfig;
use measure::{Row, header, measure_checked};

const FPS: u32 = 30;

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

fn print_table(title: &str, rows: &[Row]) {
    println!("\n{title}:\n{}", header());
    for row in rows {
        println!("{}", row.markdown());
    }
}

#[test]
fn lossy_matrix() {
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let seconds = 5;
    let rows: Vec<Row> = ["good", "medium", "bad"]
        .into_iter()
        .map(|profile| {
            let config = LossyConfig::profile(profile).expect("profile");
            let loss = Some(config.loss * 100.0);
            measure_checked(&server, profile, seconds, Some(config), loss, &|_, _| {})
        })
        .collect();
    print_table(
        &format!("Matrix with UdpLossy ({seconds} s per profile)"),
        &rows,
    );
    drop(server);
}

#[test]
#[ignore = "needs tc netem and sudo -n; CI runs it in its network matrix (netem) step"]
fn netem_matrix() {
    if !netem::available() {
        eprintln!("no `tc` or no `sudo -n`: netem_matrix skipped (see tools/netem.sh)");
        return;
    }
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let seconds = 30;
    let mut rows = Vec::new();
    for profile in ["lan", "good", "medium", "bad", "bottleneck"] {
        let _guard = netem::Guard;
        if !netem::run(&["profile", profile]) {
            eprintln!("the kernel has no sch_netem: netem_matrix skipped");
            return;
        }
        rows.push(measure_checked(
            &server,
            profile,
            seconds,
            None,
            None,
            &|_, _| {},
        ));
    }
    print_table(
        &format!("Matrix with tc netem ({seconds} s per profile)"),
        &rows,
    );
    drop(server);
}

#[test]
fn pictures_do_not_disturb_a_tight_link() {
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let seconds = 20;
    let link = Some(pictures::tight());
    let quiet = measure_checked(&server, "tight", seconds, link, None, &|_, _| {});
    let busy = measure_checked(
        &server,
        "tight-pictures",
        seconds,
        link,
        None,
        &|host, guest| pictures::exchange(host, guest, u64::from(FPS) * seconds * 6 / 10),
    );
    print_table(
        &format!("A tight link without and with pictures ({seconds} s each)"),
        &[quiet.clone(), busy.clone()],
    );
    pictures::compare(&quiet, &busy);
    drop(server);
}

#[test]
fn the_load_factor_is_measured() {
    let _serial = serial();
    let elapsed = common::encode_calibration();
    let factor = common::load_factor();
    println!(
        "encoding {} frames: {elapsed:?}; factor {factor:.2}",
        common::CALIBRATION_FRAMES
    );
    assert!((1.0..=3.0).contains(&factor));
}

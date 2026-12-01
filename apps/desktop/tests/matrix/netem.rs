use std::process::Command;

pub fn available() -> bool {
    let tc = Command::new("tc")
        .arg("-V")
        .output()
        .is_ok_and(|output| output.status.success());
    let sudo = Command::new("sudo")
        .args(["-n", "true"])
        .output()
        .is_ok_and(|output| output.status.success());
    tc && sudo
}

pub fn run(args: &[&str]) -> bool {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/netem.sh");
    Command::new("sudo")
        .arg("-n")
        .arg(script)
        .args(args)
        .status()
        .is_ok_and(|status| status.success())
}

pub struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = run(&["clear"]);
    }
}

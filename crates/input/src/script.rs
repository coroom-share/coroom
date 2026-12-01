use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::capture::Allowed;
use crate::{InputError, InputEvent};

#[cfg(test)]
mod tests;

pub const DEFAULT_PERMISSION_TIMEOUT_MS: u64 = 10_000;

fn default_timeout() -> u64 {
    DEFAULT_PERMISSION_TIMEOUT_MS
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    WaitMs(u64),
    WaitPermissions {
        #[serde(default)]
        keyboard_mouse: bool,
        #[serde(default)]
        gamepad_slot: Option<u8>,
        #[serde(default = "default_timeout")]
        timeout_ms: u64,
    },
    Event(InputEvent),
    Events {
        list: Vec<InputEvent>,
        hz: f64,
    },
    MouseMoves {
        count: u32,
        hz: f64,
        dx: i32,
        dy: i32,
        #[serde(default)]
        numbered: bool,
    },
    ReleaseAll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputScript {
    pub steps: Vec<Step>,
}

pub trait ScriptTarget {
    fn send(&self, event: InputEvent);
    fn allowed(&self) -> Allowed;
    fn stopped(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScriptReport {
    pub events: u64,
    pub elapsed: Duration,
    pub interrupted: bool,
}

fn period(hz: f64) -> Result<Duration, InputError> {
    if !hz.is_finite() || hz <= 0.0 || hz > 100_000.0 {
        return Err(InputError::Backend(format!(
            "invalid script rate: {hz} Hz (from 0 to 100000)"
        )));
    }
    Ok(Duration::from_secs_f64(1.0 / hz))
}

fn sleep_until(deadline: Instant) {
    loop {
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        let left = deadline - now;
        if left > Duration::from_millis(1) {
            std::thread::sleep(left - Duration::from_millis(1));
        } else {
            std::thread::yield_now();
        }
    }
}

impl InputScript {
    pub fn from_json(text: &str) -> Result<InputScript, InputError> {
        serde_json::from_str(text)
            .map_err(|err| InputError::Backend(format!("invalid input script: {err}")))
    }

    pub fn from_file(path: &std::path::Path) -> Result<InputScript, InputError> {
        let text = std::fs::read_to_string(path).map_err(|err| {
            InputError::Backend(format!("could not read {}: {err}", path.display()))
        })?;
        Self::from_json(&text)
    }

    pub fn play(&self, target: &dyn ScriptTarget) -> Result<ScriptReport, InputError> {
        let start = Instant::now();
        let mut report = ScriptReport::default();
        let send = |event: InputEvent, report: &mut ScriptReport| {
            target.send(event);
            report.events += 1;
        };
        for step in &self.steps {
            if target.stopped() {
                report.interrupted = true;
                break;
            }
            match step {
                Step::WaitMs(ms) => sleep_until(Instant::now() + Duration::from_millis(*ms)),
                Step::WaitPermissions {
                    keyboard_mouse,
                    gamepad_slot,
                    timeout_ms,
                } => {
                    let deadline = Instant::now() + Duration::from_millis(*timeout_ms);
                    loop {
                        let allowed = target.allowed();
                        let kbm = !keyboard_mouse || allowed.keyboard_mouse;
                        let pad = match gamepad_slot {
                            None => true,
                            Some(0) => allowed.gamepad_slot.is_some(),
                            Some(slot) => allowed.gamepad_slot == Some(*slot),
                        };
                        if kbm && pad {
                            break;
                        }
                        if target.stopped() || Instant::now() >= deadline {
                            return Err(InputError::NotReady(format!(
                                "the host did not grant the script permissions in {timeout_ms} \
                                 ms (it has: {})",
                                allowed.label()
                            )));
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                Step::Event(event) => send(*event, &mut report),
                Step::ReleaseAll => send(InputEvent::ReleaseAll, &mut report),
                Step::Events { list, hz } => {
                    let period = period(*hz)?;
                    let begin = Instant::now();
                    for (i, event) in list.iter().enumerate() {
                        sleep_until(begin + period * i as u32);
                        send(*event, &mut report);
                    }
                }
                Step::MouseMoves {
                    count,
                    hz,
                    dx,
                    dy,
                    numbered,
                } => {
                    let period = period(*hz)?;
                    let begin = Instant::now();
                    for i in 0..*count {
                        sleep_until(begin + period * i);
                        if i % 256 == 0 && target.stopped() {
                            report.interrupted = true;
                            break;
                        }
                        let dx = if *numbered {
                            i32::try_from(i).map_or(i32::MAX, |i| i.saturating_add(1))
                        } else {
                            *dx
                        };
                        send(InputEvent::MouseMove { dx, dy: *dy }, &mut report);
                    }
                }
            }
        }
        report.elapsed = start.elapsed();
        Ok(report)
    }
}

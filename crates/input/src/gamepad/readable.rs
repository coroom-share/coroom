use std::path::Path;

pub fn controllers_readable() -> Result<(), String> {
    if cfg!(target_os = "linux") {
        unreadable_joysticks(Path::new("/sys/class/input"), Path::new("/run/udev/data"))
    } else {
        Ok(())
    }
}

pub(super) fn unreadable_joysticks(class: &Path, udev: &Path) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(class) else {
        return Ok(());
    };
    let mut blocked = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("event") {
            continue;
        }
        let Some(dev) = std::fs::read_to_string(entry.path().join("dev")).ok() else {
            continue;
        };
        let Some((major, minor)) = dev.trim().split_once(':') else {
            continue;
        };
        let data = udev.join(format!("c{major}:{minor}"));
        let joystick = std::fs::read_to_string(data)
            .is_ok_and(|text| text.lines().any(|line| line == "E:ID_INPUT_JOYSTICK=1"));
        if !joystick {
            continue;
        }
        let node = Path::new("/dev/input").join(&name);
        if std::fs::File::open(&node).is_err() {
            blocked.push(name);
        }
    }
    if blocked.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "controllers that cannot be opened: {}",
            blocked.join(", ")
        ))
    }
}

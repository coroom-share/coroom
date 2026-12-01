pub(super) fn doctor_labels() -> [(&'static str, &'static str); 17] {
    [
        ("Operating system", t!("diagnostics-doctor-system")),
        ("Protocol version", t!("diagnostics-doctor-protocol")),
        (
            "Compiled capture backends",
            t!("diagnostics-doctor-backends"),
        ),
        ("Screen capture", t!("diagnostics-doctor-capture")),
        ("Graphics adapter", t!("diagnostics-doctor-adapter")),
        (
            "Router (opening the UDP port for the direct connection)",
            t!("diagnostics-doctor-router"),
        ),
        ("Host input", t!("diagnostics-doctor-input")),
        (
            "Guest gamepads (HID interfaces)",
            t!("diagnostics-doctor-guest-pads"),
        ),
        ("Audio", t!("diagnostics-doctor-audio")),
        (
            "Video codecs (a real probe of each combination)",
            t!("diagnostics-doctor-codecs"),
        ),
        ("Zero copy", t!("diagnostics-doctor-zero-copy")),
        (
            "4:4:4 and HDR10 (from each backend's table)",
            t!("diagnostics-doctor-formats"),
        ),
        ("gamepads at once", t!("diagnostics-doctor-pad-slots")),
        ("encodes 4:4:4", t!("diagnostics-doctor-encodes-444")),
        ("encodes HDR10", t!("diagnostics-doctor-encodes-hdr")),
        ("decodes 4:4:4", t!("diagnostics-doctor-decodes-444")),
        ("devices", t!("diagnostics-doctor-devices")),
    ]
}

pub(super) fn translated(line: &str) -> String {
    let text = line.trim_start();
    let indent = &line[..line.len() - text.len()];
    doctor_labels()
        .into_iter()
        .find_map(|(english, label)| {
            let rest = text.strip_prefix(english)?;
            rest.starts_with(':')
                .then(|| format!("{indent}{label}{rest}"))
        })
        .unwrap_or_else(|| line.to_owned())
}

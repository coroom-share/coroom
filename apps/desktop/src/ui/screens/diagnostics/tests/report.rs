use super::*;

#[test]
fn the_percentile_toggle_changes_the_stages() {
    let mut app = base(Mode::Light, Fonts::default());
    shots::guest_relay(&mut app);
    app.update(Message::Diagnostics(Msg::Percentile(Percentile::P95)));
    assert_eq!(app.diagnostics.percentile, Percentile::P95);
    let summary = app.diagnostics.guest.summary.as_ref().expect("summary");
    let p50 = groups(summary, Percentile::P50).expect("p50");
    let p95 = groups(summary, Percentile::P95).expect("p95");
    assert!(p95[2] > p50[2], "the network varies: p95 is higher");
}

#[test]
fn the_copied_report_has_no_addresses_nor_names() {
    let forbidden = [
        "192.0.2.",
        "198.51.100.",
        "203.0.113.",
        "100.64.",
        "192.168.",
        "2001:db8",
        "coroom.example.com",
    ];
    let names = ["Ana", "ana", "Bea", "Carla", "Dani", "Fran", "Gael"];
    for build in [
        shots::guest_relay as fn(&mut App),
        shots::guest_direct,
        shots::lobby,
        shots::host,
    ] {
        let mut app = base(Mode::Light, Fonts::default());
        build(&mut app);
        app.toasts.clear();
        let effects = app.update(Message::Diagnostics(Msg::CopyReport));
        let [Effect::Copy(text)] = effects.as_slice() else {
            panic!("the report should be copied: {effects:?}");
        };
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.text == t!("diagnostics-report-copied"))
        );
        for needle in forbidden {
            assert!(!text.contains(needle), "{needle:?} in the report:\n{text}");
        }
        for name in names {
            assert!(!has_word(text, name), "{name:?} in the report:\n{text}");
        }
        assert!(text.contains(app.version), "it carries the version");
        assert!(
            text.contains("Graphics adapter"),
            "it carries the adapter line:\n{text}"
        );
    }
    let mut app = base(Mode::Light, Fonts::default());
    shots::guest_relay(&mut app);
    let text = report(&app);
    assert!(text.contains(t!("diagnostics-class-cgnat")));
    assert!(text.contains(t!("diagnostics-result-without-response")));
    assert!(text.contains(t!("diagnostics-anon-private")), "{text}");
    assert!(text.contains(t!("diagnostics-stage-network")));
    let mbit = format!("94{}0 Mbit/s", t!("number-decimal"));
    assert!(text.contains(&mbit), "{text}");
    assert!(text.contains(t!("diagnostics-report-path-relay")));
}

#[test]
fn the_doctor_drops_paths_and_device_names() {
    let lines: Vec<String> = [
        "coroom 1.0.0",
        "Data directory: /home/example/.local/share/coroom",
        "Log: /home/example/.local/state/coroom/coroom.log",
        "System keyring: available",
        "Graphics adapter: GPU (Vulkan 1.4)",
        "Audio:",
        "  PipeWire: application capture",
        "  microphone: 'alsa_input.usb' — Ana's headset (default)",
        "  output: 'alsa_output.pci' — Speakers (default)",
        "  application: 'game.exe' — Ana's game",
        "  devices: none",
        "Router (open the UDP port for the direct connection):",
        "  gateway: 192.168.1.1 (adapter MTU: 1500)",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let kept = doctor_lines(&lines);
    assert_eq!(kept.len(), 6, "{kept:?}");
    assert!(kept.iter().all(|line| !line.contains("/home/")));
    assert!(kept.iter().all(|line| !line.contains("Ana")));
    assert!(kept.iter().any(|line| line.contains("PipeWire")));
    let scrubbed = scrub(&kept.join("\n"), &[]);
    assert!(scrubbed.contains("gateway: [local network]"));
}

#[test]
fn the_computer_block_says_its_labels_in_the_ui_language() {
    let english: Vec<&str> = doctor_labels()
        .iter()
        .map(|(english, _)| *english)
        .collect();
    for line in crate::ui::shots::sample_doctor() {
        if let Some((label, _)) = line.split_once(": ").filter(|_| !line.starts_with(' ')) {
            assert!(english.contains(&label), "{label} has no catalog label");
        }
    }
    assert_eq!(
        translated("  gamepads at once: 4 (COROOM_MAX_GAMEPADS)"),
        format!(
            "  {}: 4 (COROOM_MAX_GAMEPADS)",
            t!("diagnostics-doctor-pad-slots")
        )
    );
    assert_eq!(
        doctor_lines(&["Zero copy:".to_owned()]),
        [format!("{}:", t!("diagnostics-doctor-zero-copy"))]
    );
    assert_eq!(translated("Coroom 1.0.0"), "Coroom 1.0.0");
}

#[test]
fn views_render_without_panicking() {
    for build in [
        shots::guest_relay as fn(&mut App),
        shots::guest_direct,
        shots::lobby,
        shots::host,
    ] {
        let mut app = base(Mode::Dark, Fonts::default());
        build(&mut app);
        let _ = view(&app);
        let _ = app.view();
    }
}

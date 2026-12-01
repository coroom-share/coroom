use std::time::Instant;

use coroom_desktop::ui::app::{App, Effect, Message, Page, Screen};
use coroom_desktop::ui::controllers::{Line, Msg, Seen, Snapshot, describe};
use coroom_desktop::ui::screens::settings::SettingsPage;
use coroom_desktop::ui::settings::Settings;
use coroom_desktop::ui::system::SystemAppearance;
use coroom_session::input::gamepad::{
    PadBus, PadChoice, PadKey, PadSource, Rejection, SeenPad, SeenState,
};
use coroom_ui::font::Fonts;
use coroom_ui::theme::Tone;

fn key(name: &str) -> PadKey {
    PadKey {
        vendor: 0x1234,
        product: name.len() as u16,
        name: name.to_owned(),
    }
}

fn pad(name: &str, bus: PadBus, state: SeenState) -> SeenPad {
    SeenPad {
        key: key(name),
        bus,
        source: PadSource::System,
        state,
        last_input: None,
    }
}

fn seen(pads: Vec<SeenPad>) -> Snapshot {
    Snapshot {
        seen: pads,
        unreadable: false,
    }
}

#[test]
fn states_follow_what_the_capture_sees() {
    let auto = PadChoice::Auto;
    assert_eq!(describe(None, &auto, Instant::now()), Seen::Looking);
    let unreadable = Snapshot {
        seen: Vec::new(),
        unreadable: true,
    };
    assert_eq!(
        describe(Some(&unreadable), &auto, Instant::now()),
        Seen::Unreadable
    );
    assert_eq!(
        describe(Some(&seen(Vec::new())), &auto, Instant::now()),
        Seen::Nothing
    );
    let duplicate = pad(
        "Pad",
        PadBus::Unknown,
        SeenState::Rejected(Rejection::ReadOverHid),
    );
    assert_eq!(
        describe(Some(&seen(vec![duplicate])), &auto, Instant::now()),
        Seen::Nothing
    );
}

#[test]
fn each_controller_says_how_it_is_connected_and_what_happens() {
    let pads = seen(vec![
        pad("Pad A", PadBus::Usb, SeenState::Active),
        pad("Pad B", PadBus::Bluetooth, SeenState::Ready),
        pad(
            "Wheel",
            PadBus::Unknown,
            SeenState::Rejected(Rejection::NeedsChoice),
        ),
        pad(
            "Pad C",
            PadBus::Usb,
            SeenState::Rejected(Rejection::CannotOpen),
        ),
    ]);
    let Seen::Pads(lines) = describe(Some(&pads), &PadChoice::Auto, Instant::now()) else {
        panic!("a list");
    };
    let line = |name: &str| lines.iter().find(|line| line.name == name).cloned();
    assert_eq!(
        line("Pad A"),
        Some(Line {
            name: "Pad A".to_owned(),
            detail: "USB · sending to the room".to_owned(),
            tone: Tone::Success,
            offer: None,
        })
    );
    let ready = line("Pad B").expect("pad b");
    assert_eq!(ready.detail, "Bluetooth · ready");
    assert_eq!(ready.offer, Some(key("Pad B")));
    let wheel = line("Wheel").expect("wheel");
    assert_eq!(wheel.tone, Tone::Warning);
    assert_eq!(wheel.offer, Some(key("Wheel")));
    let busy = line("Pad C").expect("pad c");
    assert_eq!(busy.tone, Tone::Error);
    assert!(
        busy.detail.contains("another app has it open"),
        "{}",
        busy.detail
    );
    assert_eq!(busy.offer, None);
    let chosen = PadChoice::Pad(key("Pad B"));
    let Seen::Pads(lines) = describe(Some(&pads), &chosen, Instant::now()) else {
        panic!("a list");
    };
    assert!(lines.iter().all(|line| line.offer != Some(key("Pad B"))));
}

#[test]
fn the_block_never_names_another_app_or_store() {
    for (language, sources) in coroom_desktop::l10n::CATALOGS {
        let catalog = sources.iter().flat_map(|source| source.lines());
        for line in catalog.filter(|line| line.starts_with("controllers-")) {
            let lower = line.to_lowercase();
            assert!(!lower.contains("steam"), "{language}: {line}");
        }
    }
}

#[test]
fn actions_rescan_choose_and_explain() {
    let mut app = App::new(
        Settings::default(),
        SystemAppearance::default(),
        Fonts::default(),
        Instant::now(),
    );
    let effects = app.update(Message::Controllers(Msg::DetectAgain));
    assert!(matches!(effects.as_slice(), [Effect::RescanControllers]));
    let effects = app.update(Message::Controllers(Msg::Use(key("Wheel"))));
    assert_eq!(app.settings.input.pad, PadChoice::Pad(key("Wheel")));
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::SetPadChoice(PadChoice::Pad(k)) if *k == key("Wheel"))
    ));
    app.update(Message::Controllers(Msg::Seen(Some(seen(Vec::new())))));
    assert_eq!(app.controllers, Some(seen(Vec::new())));
    app.screen = Screen::Main;
    app.update(Message::Controllers(Msg::Explain));
    assert_eq!(app.page, Page::Settings);
    assert_eq!(app.settings_page.page, SettingsPage::Gamepads);
}

#[test]
fn a_controller_that_just_moved_says_so() {
    let now = Instant::now();
    let mut moved = pad("Pad A", PadBus::Usb, SeenState::Active);
    moved.last_input = Some(now);
    let mut still = pad("Pad B", PadBus::Usb, SeenState::Ready);
    still.last_input = now.checked_sub(std::time::Duration::from_secs(5));
    let Seen::Pads(lines) = describe(Some(&seen(vec![moved, still])), &PadChoice::Auto, now) else {
        panic!("a list");
    };
    assert_eq!(
        lines[0].detail,
        "USB · sending to the room · input arriving"
    );
    assert_eq!(lines[1].detail, "USB · ready");
}

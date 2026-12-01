use super::*;

fn live_room() -> App {
    let mut app = app();
    open_room(&mut app);
    app.host.motion.live_since = app.now.checked_sub(Duration::from_secs(60));
    app
}

fn later(app: &mut App, seconds: u64) -> Vec<Effect> {
    app.now += Duration::from_secs(seconds);
    app.update(Message::Tick)
}

fn notified(effects: &[Effect]) -> Vec<&str> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::RoomNotify(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_stopped_encoder_pauses_the_live_clock_and_notifies_after_three_seconds() {
    let mut app = live_room();
    assert_eq!(live_seconds(&app), Some(60));
    raise(&mut app, HostAlert::EncoderStopped);
    assert!(held(&app));
    assert_eq!(
        HostAlert::EncoderStopped.text(),
        "Video encoder stopped. Restarting…"
    );
    assert!(HostAlert::EncoderStopped.action().is_none());
    assert!(notified(&later(&mut app, 2)).is_empty(), "not before 3 s");
    assert_eq!(live_seconds(&app), Some(60), "the clock pauses");
    assert_eq!(
        notified(&later(&mut app, 1)),
        ["Video encoder stopped. Restarting…"]
    );
    assert!(notified(&later(&mut app, 5)).is_empty(), "only once");
    clear(&mut app, true);
    assert!(app.host.alerting.alert.is_none() && !held(&app));
    assert_eq!(live_seconds(&app), Some(60), "it resumes where it paused");
    later(&mut app, 2);
    assert_eq!(live_seconds(&app), Some(62));
}

#[test]
fn a_failed_encoder_offers_the_automatic_one() {
    let mut app = live_room();
    app.settings.video.encoder = EncoderChoice::Software;
    raise(&mut app, HostAlert::EncoderStopped);
    later(&mut app, 4);
    raise(&mut app, HostAlert::EncoderFailed);
    assert_eq!(
        notified(&later(&mut app, 0)),
        ["Video encoder failed."],
        "the final state is told at once once past 3 s"
    );
    let (label, message) = HostAlert::EncoderFailed.action().expect("button");
    assert_eq!(label, "Choose automatic");
    let effects = app.update(message);
    assert_eq!(effects, [Effect::SetEncoding, Effect::SaveSettings]);
    assert_eq!(app.settings.video.encoder, EncoderChoice::Auto);
    assert_eq!(app.host.alerting.alert, Some(HostAlert::EncoderStopped));
}

#[test]
fn a_short_server_loss_says_nothing_outside_the_room_page() {
    let mut app = live_room();
    raise(&mut app, HostAlert::ServerLost);
    assert!(!held(&app), "the video keeps flowing to guests");
    assert_eq!(HostAlert::ServerLost.text(), "Server lost. Retrying…");
    later(&mut app, 2);
    clear(&mut app, false);
    assert!(notified(&later(&mut app, 5)).is_empty());
    raise(&mut app, HostAlert::ServerUnreachable);
    let (label, message) = HostAlert::ServerUnreachable.action().expect("button");
    assert_eq!(label, "Close the room");
    app.update(message);
    assert!(matches!(app.dialog, Some(Dialog::StopSharing)));
    app.update(Message::Event(Event::HostEnded(None)));
    assert!(app.host.alerting.alert.is_none());
}

#[test]
fn the_notices_follow_the_session_troubles() {
    use coroom_session::remote::Trouble;
    let mut app = live_room();
    let trouble = |app: &mut App, trouble: Trouble, active: bool| {
        app.update(Message::Event(Event::Host(SessionEvent::Trouble {
            trouble,
            active,
        })));
    };
    trouble(&mut app, Trouble::EncoderStopped, true);
    assert_eq!(app.host.alerting.alert, Some(HostAlert::EncoderStopped));
    trouble(&mut app, Trouble::EncoderFailed, true);
    assert_eq!(app.host.alerting.alert, Some(HostAlert::EncoderFailed));
    trouble(&mut app, Trouble::EncoderStopped, false);
    assert_eq!(
        app.host.alerting.alert,
        Some(HostAlert::EncoderFailed),
        "the end of another trouble does not clear this one"
    );
    trouble(&mut app, Trouble::EncoderFailed, false);
    assert_eq!(app.host.alerting.alert, None);
    assert!(!held(&app));
    trouble(&mut app, Trouble::NoVideo, true);
    assert_eq!(app.host.alerting.alert, None, "not a host notice");
}

#[test]
fn the_server_pill_agrees_with_a_server_notice() {
    let mut app = live_room();
    app.server_status.online = Some(true);
    app.server_status.rtt_ms = Some(12.0);
    assert_eq!(app.server_online(), Some(true));
    raise(&mut app, HostAlert::ServerLost);
    assert_eq!(app.server_online(), Some(false));
    assert_eq!(app.server_tone(), Tone::Neutral);
    assert_eq!(app.own_lamp(), Some(Tone::Neutral));
    assert!(
        !app.server_badge_text().contains("12"),
        "no latency while lost"
    );
    clear(&mut app, false);
    assert_eq!(app.server_online(), Some(true));
    raise(&mut app, HostAlert::EncoderStopped);
    assert_eq!(app.server_online(), Some(true), "only server notices count");
}

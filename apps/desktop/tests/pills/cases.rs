use std::rc::Rc;

use coroom_desktop::ui::app::{App, Message, ServerStatus};
use coroom_desktop::ui::screens::chat;
use coroom_desktop::ui::shots;
use coroom_ui::Element;
use coroom_ui::theme::Tone;
use coroom_ui::widget as ui;
use iced_widget::Space;

pub struct Case {
    pub name: &'static str,
    pub vertical: bool,
    pub edge: f32,
    pub build: Box<dyn Fn() -> Element<'static, Message>>,
}

fn case(
    name: &'static str,
    vertical: bool,
    edge: f32,
    build: impl Fn() -> Element<'static, Message> + 'static,
) -> Case {
    Case {
        name,
        vertical,
        edge,
        build: Box::new(build),
    }
}

pub fn app_with_rtt(rtt: f64) -> App {
    let mut app = shots::scene("05-home-light").expect("home scene").app;
    app.server_status = ServerStatus {
        rtt_ms: Some(rtt),
        online: Some(true),
    };
    app
}

pub type Servers = Rc<Vec<App>>;

pub fn servers() -> Servers {
    Rc::new([2.0, 48.0, 150.0].map(app_with_rtt).into())
}

pub fn cases(servers: &Servers) -> Vec<Case> {
    let server = |index: usize| {
        let servers = Rc::clone(servers);
        move || servers[index].server_badge()
    };
    let line = |value: &str| ui::badge_text(value.to_owned());
    vec![
        case("status", true, 2.0, || {
            ui::status_badge(Tone::Success, "SHARING")
        }),
        case("status-online", true, 2.0, || {
            ui::status_badge(Tone::Success, "ONLINE")
        }),
        case("status-text", false, 2.0, || {
            ui::status_badge(Tone::Neutral, "Waiting for guests")
        }),
        case("latency-1-digit", true, 2.0, move || {
            ui::status_badge_steady(Tone::Success, line("2 ms"), [line("888 ms").into()], true)
        }),
        case("latency-2-digits", true, 2.0, move || {
            ui::status_badge_steady(Tone::Warning, line("14 ms"), [line("888 ms").into()], true)
        }),
        case("counter-1", true, 1.0, || ui::rail_count("2")),
        case("counter-2", true, 1.0, || ui::rail_count("12")),
        case("tag-green", true, 1.0, || coroom_ui::tag::live("LIVE")),
        case("tag-gray", true, 1.0, || coroom_ui::tag::later("ON ENTRY")),
        case("unread-1", true, 3.0, || {
            chat::with_unread(Space::new().width(32).height(32), 8, 32.0)
        }),
        case("unread-2", true, 3.0, || {
            chat::with_unread(Space::new().width(32).height(32), 42, 32.0)
        }),
        case("server-2-ms", false, 2.0, server(0)),
        case("server-48-ms", false, 2.0, server(1)),
        case("server-150-ms", false, 2.0, server(2)),
        case("server-2-ms-after-150", false, 2.0, {
            let servers = Rc::clone(servers);
            let calls = std::cell::Cell::new(0_u32);
            move || {
                calls.set(calls.get() + 1);
                let index = if calls.get() % 2 == 1 { 2 } else { 0 };
                servers[index].server_badge()
            }
        }),
    ]
}

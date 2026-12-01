mod cases;
mod faces;
mod measure;

use coroom_desktop::ui::app::Message;
use coroom_desktop::ui::shots::ShotRenderer;
use coroom_ui::font::Fonts;
use coroom_ui::theme::{Accent, Mode};
use coroom_ui::{Element, Theme};
use iced_core::widget::Id;
use iced_core::widget::operation::Operation;
use iced_core::{Length, Rectangle, Size};
use iced_runtime::user_interface::{Cache, UserInterface};
use iced_widget::{center, container};

use cases::{app_with_rtt, cases, servers};
use faces::describe_faces;
use measure::{measure, write_png};

const CANVAS: (u32, u32) = (360, 48);

const FONTS: [&str; 2] = ["Inter", "FreeSans"];

const PILL_ID: &str = "server-pill";

#[test]
fn pill_content_is_centered_and_the_server_pill_keeps_its_width() {
    let mut shots = match ShotRenderer::new() {
        Ok(shots) => shots,
        Err(err) => {
            eprintln!("no pill test: {err}");
            return;
        }
    };
    let servers = servers();
    let mut failures = Vec::new();
    for family in FONTS {
        let fonts = Fonts::detect(Some(&format!("{family} 11")));
        if fonts.family != family {
            eprintln!("no {family}: measuring with the others only");
            continue;
        }
        eprintln!(
            "{family}: capitals {:+.4} em from the centre",
            coroom_ui::font::cap_drop()
        );
        describe_faces(family);
        for mode in [Mode::Light, Mode::Dark] {
            let theme = Theme::new(mode, Accent::Blue, fonts);
            for case in cases(&servers) {
                for scale in [1.0_f32, 2.0] {
                    let build = || -> Element<'static, Message> {
                        center((case.build)())
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .into()
                    };
                    let (width, height, rgba) = shots.draw(build, CANVAS, &theme, scale);
                    let name = format!("{family}-{}-{mode:?}-x{scale}", case.name).to_lowercase();
                    write_png(&name, width, height, &rgba);
                    let edge = (case.edge * scale).ceil() as u32;
                    let m = measure(width, height, &rgba, edge);
                    eprintln!(
                        "{name}: left {} right {} top {} bottom {} (pill {:?}, ink {:?})",
                        m.left, m.right, m.top, m.bottom, m.pill, m.ink
                    );
                    if (m.left - m.right).abs() > 1 {
                        failures.push(format!("{name}: left {} and right {}", m.left, m.right));
                    }
                    if case.vertical && (m.top - m.bottom).abs() > 1 {
                        failures.push(format!("{name}: top {} and bottom {}", m.top, m.bottom));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "content off-centre in its pills:\n{}",
        failures.join("\n")
    );

    Fonts::detect(Some("Inter 11"));
    let widths: Vec<f32> = {
        let renderer = shots.renderer();
        let mut cache = Cache::new();
        let mut widths = Vec::new();
        for rtt in [2.0, 48.0, 2.0, 150.0, 9.0] {
            let app = app_with_rtt(rtt);
            let element: Element<'_, Message> =
                container(app.server_badge()).id(Id::new(PILL_ID)).into();
            let mut interface =
                UserInterface::build(element, Size::new(400.0, 60.0), cache, renderer);
            let mut found = Found(None);
            interface.operate(renderer, &mut found);
            widths.push(found.0.expect("the server pill").width);
            cache = interface.into_cache();
        }
        widths
    };
    eprintln!("server pill widths (2, 48, 2, 150, 9 ms): {widths:?}");
    assert!(
        widths[1] > widths[0],
        "48 ms widens the 2 ms one: {widths:?}"
    );
    assert_eq!(
        widths[2], widths[1],
        "back at 2 ms it does not narrow: {widths:?}"
    );
    assert!(widths[3] > widths[2], "150 ms widens it again: {widths:?}");
    assert_eq!(
        widths[4], widths[3],
        "and it does not narrow afterwards: {widths:?}"
    );
}

struct Found(Option<Rectangle>);

impl Operation for Found {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&Id::new(PILL_ID)) {
            self.0 = Some(bounds);
        }
    }
}

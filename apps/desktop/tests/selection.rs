use coroom_desktop::ui::shots::ShotRenderer;
use coroom_ui::Theme;
use coroom_ui::font::Fonts;
use coroom_ui::selectable::selectable;
use coroom_ui::theme::{Accent, Mode};
use iced_core::keyboard::{self, Key, Location, Modifiers, key};
use iced_core::{Event, Point, mouse};

const SIZE: (u32, u32) = (480, 120);

#[derive(Debug, Clone, PartialEq)]
enum Out {
    Copy(String),
    Link(String),
}

fn moved(at: Point) -> (Event, Point) {
    (Event::Mouse(mouse::Event::CursorMoved { position: at }), at)
}

fn press(at: Point) -> (Event, Point) {
    (
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        at,
    )
}

fn release(at: Point) -> (Event, Point) {
    (
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        at,
    )
}

fn right(at: Point) -> (Event, Point) {
    (
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        at,
    )
}

fn ctrl_c(at: Point) -> (Event, Point) {
    (
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character("c".into()),
            modified_key: Key::Character("c".into()),
            physical_key: key::Physical::Code(key::Code::KeyC),
            location: Location::Standard,
            modifiers: Modifiers::CTRL,
            text: None,
            repeat: false,
        }),
        at,
    )
}

fn drag(from: Point, to: Point) -> Vec<(Event, Point)> {
    let middle = Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    vec![
        moved(from),
        press(from),
        moved(middle),
        moved(to),
        release(to),
    ]
}

fn run(
    renderer: &mut ShotRenderer,
    content: &str,
    link: Option<std::ops::Range<usize>>,
    events: &[(Event, Point)],
) -> (Vec<Out>, (u32, u32, Vec<u8>)) {
    let theme = Theme::new(Mode::Dark, Accent::Blue, Fonts::default());
    let links = link.map(|range| (range, "https://coroom.example.com".to_owned()));
    let widget = selectable(content)
        .links(links)
        .size(16)
        .on_copy(Out::Copy)
        .on_link(Out::Link);
    renderer.interact(widget.into(), SIZE, &theme, events)
}

#[test]
fn chat_text_selects_copies_and_opens_links() {
    let mut renderer = match ShotRenderer::new() {
        Ok(renderer) => renderer,
        Err(err) => {
            eprintln!("no selection test: {err}");
            return;
        }
    };
    let text = "hello world, see you in the room";
    let start = Point::new(1.0, 8.0);

    let mut events = drag(start, Point::new(70.0, 8.0));
    events.push(ctrl_c(Point::new(70.0, 8.0)));
    let (out, shot) = run(&mut renderer, text, None, &events);
    let [Out::Copy(copied)] = out.as_slice() else {
        panic!("a single copy, not {out:?}");
    };
    assert!(
        !copied.is_empty() && copied.len() < text.len() && text.starts_with(copied.as_str()),
        "copied {copied:?}"
    );
    if let Some(dir) = std::env::var_os("COROOM_SHOTS_DIR") {
        let (width, height, rgba) = shot;
        let file = std::fs::File::create(std::path::Path::new(&dir).join("chat-selection.png"))
            .expect("screenshot file");
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .expect("PNG header")
            .write_image_data(&rgba)
            .expect("PNG data");
    }

    let mut events = drag(start, Point::new(470.0, 110.0));
    events.push(ctrl_c(start));
    let (out, _) = run(&mut renderer, text, None, &events);
    assert_eq!(out, [Out::Copy(text.to_owned())]);

    let two = "first line\nsecond line";
    let mut events = drag(start, Point::new(470.0, 30.0));
    events.push(ctrl_c(start));
    let (out, _) = run(&mut renderer, two, None, &events);
    let [Out::Copy(copied)] = out.as_slice() else {
        panic!("a single copy, not {out:?}");
    };
    assert!(copied.starts_with("first line\nsec"), "copied {copied:?}");

    let at = Point::new(20.0, 8.0);
    let events = [
        moved(at),
        press(at),
        release(at),
        press(at),
        release(at),
        press(at),
        release(at),
        ctrl_c(at),
    ];
    let (out, _) = run(&mut renderer, two, None, &events);
    assert_eq!(out, [Out::Copy("first line".to_owned())]);

    let mut events = drag(start, Point::new(70.0, 8.0));
    let away = Point::new(200.0, 100.0);
    events.extend([moved(away), press(away), release(away), ctrl_c(away)]);
    let (out, _) = run(&mut renderer, text, None, &events);
    assert_eq!(out, []);

    for from in [
        Point::new(400.0, 8.0),
        Point::new(300.0, 30.0),
        Point::new(20.0, 100.0),
    ] {
        let mut events = drag(from, Point::new(5.0, 8.0));
        events.push(ctrl_c(from));
        let (out, _) = run(&mut renderer, two, None, &events);
        assert_eq!(out, [], "dragging from {from:?} must not select");
    }

    let (out, _) = run(
        &mut renderer,
        text,
        None,
        &[moved(at), ctrl_c(at), right(at)],
    );
    assert_eq!(out, []);

    let mut events = drag(start, Point::new(70.0, 8.0));
    events.push(right(Point::new(30.0, 8.0)));
    let (out, _) = run(&mut renderer, text, None, &events);
    assert!(matches!(out.as_slice(), [Out::Copy(copied)] if text.starts_with(copied.as_str())));

    let linked = "coroom.example.com and more";
    let on_link = Point::new(10.0, 8.0);
    let events = [moved(on_link), press(on_link), release(on_link)];
    let (out, _) = run(&mut renderer, linked, Some(0..18), &events);
    assert_eq!(out, [Out::Link("https://coroom.example.com".to_owned())]);
    let mut events = drag(on_link, Point::new(120.0, 8.0));
    events.push(ctrl_c(on_link));
    let (out, _) = run(&mut renderer, linked, Some(0..18), &events);
    assert!(
        matches!(out.as_slice(), [Out::Copy(copied)] if !copied.is_empty() && linked.contains(copied.as_str())),
        "dragging over the link selects: {out:?}"
    );
}

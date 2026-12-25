use coroom_ui::avatar::{self, AvatarImage, SeatNames, SeatRow, Seated};
use coroom_ui::icon::Icon;
use coroom_ui::style::Surface;
use coroom_ui::theme::Tone;
use coroom_ui::tokens::seat;
use coroom_ui::widget::{self as ui, CodeSize, Kind, NavItem};
use coroom_ui::{Element, Theme};

use crate::Msg;

pub fn gallery(theme: &Theme) -> Vec<Element<'static, Msg>> {
    let mut all = widgets(theme);
    all.extend(layout());
    all.extend(seats(theme));
    all
}

fn widgets(theme: &Theme) -> Vec<Element<'static, Msg>> {
    vec![
        ui::title("Title").into(),
        ui::heading("Heading").into(),
        ui::body("Body").into(),
        ui::strong("Strong").into(),
        ui::secondary("Secondary").into(),
        ui::caption("Caption").into(),
        ui::mono("K7Q2MZ", 13.0).into(),
        ui::primary("Join", Some(Msg::Press)).into(),
        ui::normal("Cancel", None).into(),
        ui::flat("Back", Some(Msg::Press)).into(),
        ui::destructive("Kick", Some(Msg::Press)).into(),
        ui::button_with(Kind::Primary, "Share", Some(Icon::ShareScreen), None).into(),
        ui::icon_button(Icon::Copy, "Copy", Some(Msg::Press)),
        ui::with_tooltip(ui::body("?"), "Help"),
        ui::field("User", "ana")
            .placeholder("your user")
            .on_input(Msg::Text)
            .on_submit(Some(Msg::Press))
            .error(Some("Type your user name"))
            .hint(Some("As on the server"))
            .into(),
        ui::field("Password", String::from("change-me"))
            .secure(true)
            .monospace()
            .into(),
        ui::switch(true, Some(Msg::Toggle)),
        ui::switch(false, None::<fn(bool) -> Msg>),
        ui::select(vec![30u32, 60, 120], Some(60), Msg::Pick),
        ui::segmented(vec![
            ("Light".to_owned(), Msg::Press, true),
            ("Dark".to_owned(), Msg::Press, false),
        ]),
        ui::avatar(theme, "Bea", 32.0),
        ui::list_row(
            Some(ui::avatar(theme, "Ana", 32.0)),
            "Ana",
            Some("@ana".to_owned()),
            vec![ui::status_badge(Tone::Success, "Connected")],
        ),
        ui::boxed_list(vec![ui::body("row").into()]),
        ui::dot(Tone::Warning),
        ui::dot(Tone::Live),
        ui::status_badge(Tone::Live, "live"),
        ui::empty_seat(2, seat::ROW),
        ui::empty_seat_on(3, seat::ROW_SMALL, Surface::Overlay),
        ui::vacant_seat(seat::ROW, Surface::Card),
        ui::vacant_seat(seat::ROW_SMALL, Surface::Overlay),
        ui::code_cells("K7Q2MZ", CodeSize::Large),
        ui::code_cells("k7q 2mz", CodeSize::Small),
        ui::ticket(
            ui::list_row(
                Some(ui::avatar(theme, "Bea", 32.0)),
                "Bea invites you",
                None,
                vec![ui::code_cells("K7Q2MZ", CodeSize::Small)],
            ),
            ui::primary("Join", Some(Msg::Press)),
        ),
        ui::ticket_accent(
            ui::strong("Dani asks to join"),
            ui::primary("Let in", Some(Msg::Press)),
        ),
        ui::banner(Tone::Info, "Notice", Some(("View", Msg::Press))),
        ui::toast(Tone::Error, "Could not"),
        ui::progress("Checking…", None, 0.3),
        ui::progress("Uploading…", Some(0.5), 0.0),
        ui::ring(0.0),
        ui::ring(0.64),
        ui::drop_target("Drop to attach"),
        ui::empty_state(
            Icon::Users,
            "No friends",
            "Add someone by their name.",
            None,
        ),
        ui::error_state(
            "No network",
            "the server does not answer",
            Some(("Retry", Msg::Press)),
        ),
        ui::skeleton("Loading…", 3),
        ui::shortcut(&["Ctrl", "Alt", "G"]),
        ui::page_header(
            "Settings",
            Some("Saved as you change them".to_owned()),
            vec![],
        ),
        ui::card(ui::body("card")),
        ui::card_button(ui::body("pressable card"), Some(Msg::Press)),
        ui::section(
            "Video",
            None,
            vec![ui::pref_row(
                "HDR",
                None,
                ui::switch(false, Some(Msg::Toggle)),
            )],
        ),
        ui::copy_field("a1b2c3", Msg::Press),
        ui::gap(8.0),
        ui::fill(),
    ]
}

fn layout() -> Vec<Element<'static, Msg>> {
    let sidebar = ui::sidebar(
        ui::heading("coroom").into(),
        vec![NavItem {
            icon: Icon::Home,
            label: "Home".to_owned(),
            selected: true,
            on_press: Msg::Press,
            badge: Some("1".to_owned()),
        }],
        ui::body("Ana").into(),
    );
    let dialog = ui::dialog(
        "Leave?",
        ui::body("The room closes."),
        vec![ui::normal("Cancel", Some(Msg::Press)).into()],
    );
    vec![
        sidebar,
        ui::modal(
            ui::page("gallery", ui::body("page")),
            Some(dialog),
            Msg::Press,
            1.0,
            0.0,
        ),
        ui::with_toasts(ui::body("base"), vec![ui::toast(Tone::Success, "Done")]),
    ]
}

fn seats(theme: &Theme) -> Vec<Element<'static, Msg>> {
    let picture = AvatarImage::from_rgba_levels(vec![(4, vec![128; 64])]).expect("picture");
    let people = [
        Seated::new("Ana").picture(Some(&picture)).talking(true),
        Seated::new("Bea").lamp(Some(Tone::Success)),
        Seated::new("Carla").lamp(Some(Tone::Warning)),
    ];
    vec![
        avatar::avatar_with(theme, "Ana", Some(&picture), 36.0),
        avatar::ringed(theme, "Ana", None, 36.0, true),
        avatar::seat_lamp(
            theme,
            "Bea",
            Some(&picture),
            36.0,
            Some(Tone::Success),
            Surface::Card,
        ),
        avatar::seat_lamp(theme, "Carla", None, 36.0, None, Surface::Sidebar),
        avatar::ringed_lamp(
            theme,
            "Dani",
            None,
            44.0,
            true,
            Some(Tone::Warning),
            Surface::Window,
        ),
        avatar::seat_row(theme, &people, SeatRow::default()),
        avatar::seat_row(
            theme,
            &people,
            SeatRow::default().names(SeatNames::Below).max(2),
        ),
        avatar::seat_row(theme, &[], SeatRow::overlay().names(SeatNames::Hidden)),
    ]
}

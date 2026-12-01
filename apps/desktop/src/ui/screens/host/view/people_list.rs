use super::*;
use iced_widget::column;

pub(super) fn people_list<'a>(app: &'a App, room: &'a Room) -> Element<'a, Message> {
    let motion = &app.host.motion;
    let fall = app.motion().slide(space::M);
    let mut guests: Vec<(RowKey, Element<'a, Message>, f32)> = room
        .guests
        .iter()
        .map(|status| {
            let entered = motion
                .arrived
                .get(&status.guest)
                .map_or(1.0, |at| progress(app, *at, Token::Panel, Duration::ZERO));
            (
                RowKey::Guest(status.guest),
                guest_row(app, room, status),
                entered,
            )
        })
        .collect();
    let mut leaving: Vec<&LeavingGuest> = motion.leaving.iter().collect();
    leaving.sort_by_key(|leaving| leaving.index);
    for gone in leaving {
        let shown = 1.0 - exit_progress(app, gone.since);
        let at = gone.index.min(guests.len());
        guests.insert(
            at,
            (
                RowKey::Leaving(gone.status.guest),
                guest_row(app, room, &gone.status),
                shown,
            ),
        );
    }
    let mut rows: Vec<(RowKey, Element<'a, Message>, f32)> =
        vec![(RowKey::Me, own_row(app, room), 1.0)];
    rows.extend(guests);
    if room.guests.is_empty() {
        rows.push((
            RowKey::Empty,
            ui::empty_state(
                Icon::Users,
                t!("host-yet-not-has-joined-nobody"),
                if room.guests_muted {
                    t!("host-shares-code-muted")
                } else {
                    t!("host-shares-code-talking")
                },
                None,
            ),
            1.0,
        ));
    }
    let mut list = iced_widget::keyed::Column::new();
    for (index, (key, element, shown)) in rows.into_iter().enumerate() {
        let element: Element<'a, Message> = if index == 0 {
            element
        } else {
            column![rule::horizontal(1), element].into()
        };
        let element: Element<'a, Message> = if shown >= 1.0 {
            Collapse::new(element, 1.0).into()
        } else {
            Collapse::new(
                Shift::new(element, Vector::new(0.0, -fall * (1.0 - shown))),
                shown,
            )
            .into()
        };
        list = list.push(key, element);
    }
    container(list)
        .width(Length::Fill)
        .class(ContainerClass::Card)
        .into()
}

pub(super) fn person_row<'a>(
    app: &App,
    person: Person,
    header: Element<'a, Message>,
    details: Element<'a, Message>,
) -> Element<'a, Message> {
    let shown = app
        .host
        .motion
        .people
        .get(&person)
        .map_or(0.0, |fold| fold.shown(app.now));
    column![
        container(header)
            .padding(Padding::from([10.0, 16.0]))
            .width(Length::Fill)
            .id(person_id(person)),
        Collapse::new(
            container(details)
                .padding(Padding {
                    top: 0.0,
                    right: 16.0,
                    bottom: 14.0,
                    left: if compact(app) {
                        16.0
                    } else {
                        16.0 + size::AVATAR + 2.0 * coroom_ui::avatar::RING_PADDING + space::S
                    },
                })
                .width(Length::Fill),
            shown,
        ),
    ]
    .into()
}

pub(super) fn chevron<'a>(app: &App, person: Person, name: &str) -> Element<'a, Message> {
    let shown = app
        .host
        .motion
        .people
        .get(&person)
        .map_or(0.0, |fold| fold.shown(app.now));
    let glyph = iced_widget::svg::Svg::<'a, coroom_ui::Theme>::new(Icon::ChevronDown.handle())
        .width(Length::Fixed(size::ICON))
        .height(Length::Fixed(size::ICON))
        .rotation(Rotation::Floating(Radians(shown * std::f32::consts::PI)))
        .class(SvgClass::Secondary);
    let control = coroom_ui::animate::button(iced_widget::center(glyph))
        .width(Length::Fixed(size::CONTROL))
        .height(Length::Fixed(size::CONTROL))
        .padding(0)
        .class(ButtonClass::Flat)
        .press_scale(true)
        .on_press(on(Msg::Expand(person)));
    ui::with_tooltip(control, t!("host-options", name = name))
}

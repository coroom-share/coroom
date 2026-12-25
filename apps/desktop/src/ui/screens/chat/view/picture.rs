use iced_core::image::Handle;
use iced_widget::{Image, column};

use super::*;

const DIMMED: f32 = 0.45;

pub(super) const NOTICE: f32 = 44.0;

fn backdrop<'a>(
    look: Look,
    shown: Size,
    picture: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    center(ui::slot(picture))
        .width(Length::Fixed(shown.width))
        .height(Length::Fixed(shown.height))
        .class(match look.surface {
            Surface::Overlay => ContainerClass::OverlaySegmented,
            Surface::Window => ContainerClass::Skeleton,
        })
        .into()
}

fn pixels(handle: &Handle, shown: Size) -> Image {
    iced_widget::image(handle.clone())
        .width(Length::Fixed(shown.width))
        .height(Length::Fixed(shown.height))
        .content_fit(ContentFit::Cover)
        .border_radius(radius::CONTROL)
}

pub(super) fn tile<'a>(
    look: Look,
    still: Option<&Still>,
    (width, height): (u16, u16),
    side: f32,
) -> Element<'a, Message> {
    let shown = Size::new(side, side);
    let part = Size::new(side.min(width.into()), side.min(height.into()));
    let picture = still.map(|still| {
        let handle = still.for_tile(side, look.density);
        pixels(handle, part)
    });
    match picture {
        Some(picture) if part == shown => picture.into(),
        Some(picture) => backdrop(look, shown, Some(picture.border_radius(0.0).into())),
        None => backdrop(look, shown, None),
    }
}

fn face<'a>(
    look: Look,
    still: Option<&Still>,
    (width, height): (u16, u16),
    opacity: f32,
) -> Element<'a, Message> {
    let shown = thumb_size(width, height);
    let whole = whole_in(width, height, shown);
    let picture = still.map(|still| {
        let size = whole.unwrap_or(shown);
        let picture = pixels(&still.handle, size).opacity(opacity);
        match exact_part(still.width, still.height, size) {
            Some(part) => picture.crop(part),
            None => picture,
        }
    });
    match (picture, whole) {
        (Some(picture), None) => picture.into(),
        (Some(picture), Some(_)) => backdrop(look, shown, Some(picture.border_radius(0.0).into())),
        (None, _) => backdrop(look, shown, None),
    }
}

pub(super) fn notice_thumb<'a>(app: &'a App, picture: &ChatPicture) -> Element<'a, Message> {
    let still = app.chat.pictures.seen(picture.id).and_then(Seen::face);
    let look = Look::new(app, Surface::Overlay);
    tile(look, still, (picture.width, picture.height), NOTICE)
}

fn covered<'a>(
    face: Element<'a, Message>,
    cover: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    stack![face, center(ui::slot(cover))].into()
}

pub(super) fn received<'a>(
    app: &'a App,
    look: Look,
    picture: &'a ChatPicture,
) -> Element<'a, Message> {
    let id = picture.id;
    let pictures = &app.chat.pictures;
    let seen = pictures.seen(id);
    let still = pictures
        .frame(id, Spot::Chat)
        .or_else(|| seen.and_then(Seen::face));
    let trouble = seen.and_then(Seen::trouble);
    let note = trouble.map(|trouble| trouble_note(look, trouble, id));
    let size = (picture.width, picture.height);
    let face = face(look, still, size, if note.is_some() { DIMMED } else { 1.0 });
    let here = seen.is_some_and(|seen| seen.still.here().is_some());
    let cover = waiting(app, seen).filter(|_| !here);
    let mut area = mouse_area(covered(face, cover));
    if let Some(msg) = seen.and_then(Seen::on_click) {
        let interaction = match msg {
            PictureMsg::Open(_) => mouse::Interaction::ZoomIn,
            _ => mouse::Interaction::Pointer,
        };
        area = area.on_press(on(msg)).interaction(interaction);
    }
    column![
        match seen {
            Some(seen) => container(area).id(seen.place.clone()),
            None => container(area),
        },
        below(note),
    ]
    .into()
}

pub(super) fn unsent<'a>(app: &'a App, look: Look, item: &'a Outgoing) -> Element<'a, Message> {
    let picture = &item.ready.picture;
    let size = (picture.width, picture.height);
    let face = face(look, Some(&item.ready.still), size, DIMMED);
    let cover = item.failed.is_none().then(|| {
        let cancel = on(PictureMsg::Discard(item.ticket));
        let progress = app.chat.pictures.progress(item);
        ui::with_tooltip(
            disc(app, Some(progress), Some(Icon::Close), Some(cancel)),
            t!("chat-cancel"),
        )
    });
    let note = item.failed.as_deref().map(|reason| {
        let actions = vec![
            (t!("chat-image-retry"), PictureMsg::Retry(item.ticket)),
            (t!("chat-image-remove"), PictureMsg::Discard(item.ticket)),
        ];
        problem(look, reason, actions)
    });
    column![covered(face, cover), below(note)].into()
}

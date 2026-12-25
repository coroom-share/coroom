use super::*;
use iced_widget::column;

const VEIL: f32 = 0.94;

const BAR_SIDE: f32 = 14.0;

const BAR_GAP: f32 = 10.0;

const NAME_MAX: usize = 32;

pub fn viewer(app: &App) -> Option<Element<'_, Message>> {
    let viewer = app.chat.pictures.viewer.as_ref()?;
    let (line, clock) = viewed_line(app)?;
    let picture = line.image.as_ref()?;
    let several = viewable(app).len() > 1;
    let turn = |glyph: Icon, label: &'static str, forward: bool| -> Element<'_, Message> {
        if several {
            ui::icon_button(glyph, label, Some(on(PictureMsg::Step { forward })))
        } else {
            ui::gap(size::CONTROL)
        }
    };
    let (face, cover) = large(app, viewer, picture);
    let cover = cover.map(iced_widget::opaque);
    let layers = stack![center(iced_widget::opaque(face)), center(ui::slot(cover))];
    let stage = mouse_area(layers).on_press(on(PictureMsg::Close));
    let middle = row![
        turn(Icon::ChevronLeft, t!("chat-image-previous"), false),
        stage,
        turn(Icon::ChevronRight, t!("chat-image-next"), true),
    ]
    .spacing(space::XS)
    .padding(Padding {
        top: 0.0,
        right: space::S,
        bottom: VIEWER_BOTTOM,
        left: space::S,
    })
    .height(Length::Fill)
    .align_y(Alignment::Center);
    let shown = VEIL * app.overlay_shown();
    Some(iced_widget::opaque(
        container(column![bar(app, viewer, line, clock), middle])
            .width(Length::Fill)
            .height(Length::Fill)
            .class(ContainerClass::VideoCover(shown)),
    ))
}

fn bar<'a>(
    app: &'a App,
    viewer: &Viewer,
    line: &'a ChatLine,
    clock: &'a str,
) -> Element<'a, Message> {
    let you = app
        .account
        .as_ref()
        .filter(|_| line.own)
        .map(|account| account.display_name.as_str());
    let seed = author_name(line, you);
    let name = if line.own {
        t!("chat-your").to_owned()
    } else {
        seed.clone()
    };
    let photo = avatars::of_member(app, line.author.guest, line.own);
    let can_save = !viewer.saving && app.chat.pictures.is_ready(viewer.id);
    row![
        avatars::view(app, &seed, photo, AUTHOR_SEAT),
        ui::strong(ui::ellipsize(&name, NAME_MAX).into_owned()).class(TextClass::Overlay),
        text(clock)
            .size(type_size::BODY)
            .class(TextClass::OverlaySecondary),
        ui::fill(),
        ui::button_with(
            Kind::Normal,
            t!("chat-image-save"),
            Some(Icon::Download),
            can_save.then_some(on(PictureMsg::Save)),
        ),
        ui::icon_button(
            Icon::Close,
            t!("chat-image-close"),
            Some(on(PictureMsg::Close))
        ),
    ]
    .spacing(BAR_GAP)
    .padding(Padding::from([0.0, BAR_SIDE]))
    .height(Length::Fixed(VIEWER_BAR))
    .align_y(Alignment::Center)
    .into()
}

fn large<'a>(
    app: &'a App,
    viewer: &'a Viewer,
    picture: &'a ChatPicture,
) -> (Element<'a, Message>, Option<Element<'a, Message>>) {
    let pictures = &app.chat.pictures;
    let seen = pictures.seen(viewer.id);
    let shown = fitted(picture.width, picture.height, viewer_stage(app.window));
    let sharp = pictures
        .frame(viewer.id, Spot::Viewer)
        .or_else(|| Some(&pictures.large(viewer.id)?.still));
    let still = sharp.or_else(|| seen.and_then(Seen::face));
    let own = still.and_then(|still| own_size(still.width, still.height, shown, app.scale));
    let size = own.map_or(shown, |(_, size)| size);
    let (width, height) = (Length::Fixed(size.width), Length::Fixed(size.height));
    let face: Element<'a, Message> = match still {
        Some(still) => {
            let image = iced_widget::image(still.handle.clone())
                .width(width)
                .height(height)
                .content_fit(ContentFit::Fill);
            match own {
                Some((part, _)) => image.crop(part).into(),
                None => image.into(),
            }
        }
        None => container(Space::new()).width(width).height(height).into(),
    };
    let look = Look::new(app, Surface::Overlay);
    let boxed = |note: Element<'a, Message>| -> Element<'a, Message> {
        container(note)
            .padding(Padding::from([space::XXS, space::S]))
            .class(ContainerClass::Overlay)
            .into()
    };
    let failed = viewer.failed.then_some(Trouble::Broken);
    let cover = match seen.and_then(Seen::trouble).or(failed) {
        None | Some(Trouble::Broken) if sharp.is_some() => None,
        Some(trouble) => Some(boxed(trouble_note(look, trouble, viewer.id))),
        None => waiting(app, seen),
    };
    (face, cover)
}

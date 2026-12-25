use super::*;

const TILE: f32 = 64.0;

const REMOVE: f32 = 22.0;

const REMOVE_GLYPH: f32 = 12.0;

const TAG: f32 = 10.0;

pub(super) fn attach_button<'a>(app: &App, look: Look) -> Element<'a, Message> {
    let ready = app.chat.ready;
    let free = app.chat.pictures.has_room();
    let on_press = (ready && app.chat.pictures.can_pick()).then_some(on(PictureMsg::Attach));
    let glyph = match (on_press.is_some(), look.surface) {
        (false, Surface::Window) => SvgClass::Disabled,
        (false, Surface::Overlay) => SvgClass::OverlaySecondary,
        (true, Surface::Window) => SvgClass::Text,
        (true, Surface::Overlay) => SvgClass::Overlay,
    };
    let class = match look.surface {
        Surface::Window => ButtonClass::Flat,
        Surface::Overlay => ButtonClass::Overlay { active: false },
    };
    ui::with_tooltip(
        button(center(icon_with(Icon::Image, 18.0, glyph)))
            .width(Length::Fixed(size::CONTROL))
            .height(Length::Fixed(size::CONTROL))
            .padding(0)
            .class(class)
            .on_press_maybe(on_press),
        match (ready, free) {
            (false, _) => t!("chat-waiting-keys-short"),
            (true, false) => t!("chat-image-limit"),
            (true, true) => t!("chat-image-attach"),
        },
    )
}

pub(super) fn tray<'a>(app: &'a App, look: Look) -> Option<Element<'a, Message>> {
    let tray = &app.chat.pictures.tray;
    (!tray.is_empty()).then(|| {
        let tiles = tray.iter().map(|item| waiting_tile(app, look, item));
        container(iced_widget::Row::with_children(tiles).spacing(space::XS))
            .padding(Padding {
                bottom: space::XS,
                ..Padding::ZERO
            })
            .into()
    })
}

fn waiting_tile<'a>(app: &'a App, look: Look, item: &'a Attachment) -> Element<'a, Message> {
    let ready = item.ready.as_ref();
    let size = ready.map_or((0, 0), |ready| (ready.picture.width, ready.picture.height));
    let face = tile(look, ready.map(|ready| &ready.still), size, TILE);
    let remove = button(center(icon_with(
        Icon::Close,
        REMOVE_GLYPH,
        SvgClass::Overlay,
    )))
    .width(Length::Fixed(REMOVE))
    .height(Length::Fixed(REMOVE))
    .padding(0)
    .class(ButtonClass::OverlayDisc)
    .on_press(on(PictureMsg::Detach(item.ticket)));
    let corner = container(ui::with_tooltip(remove, t!("chat-image-remove")))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(space::XXS)
        .align_x(iced_core::alignment::Horizontal::Right);
    let pending = item.ready.is_none().then(|| {
        let glyph = match look.surface {
            Surface::Overlay => SvgClass::OverlaySecondary,
            Surface::Window => SvgClass::Secondary,
        };
        center(icon_with(Icon::Image, size::ICON, glyph)).into()
    });
    let animated = item.ready.as_ref().is_some_and(|ready| ready.is_animated());
    let tag = animated.then(|| {
        container(
            container(
                text(t!("chat-image-animated"))
                    .size(TAG)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Overlay),
            )
            .padding(Padding::from([1.0, 5.0]))
            .class(ContainerClass::OverlayPill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(space::XXS)
        .align_y(iced_core::alignment::Vertical::Bottom)
        .into()
    });
    let floating = Night::over(stack![corner, ui::slot(tag)], Some(app.dark));
    stack![face, ui::slot(pending), floating].into()
}

pub(super) fn drop_layer<'a>(app: &App) -> Element<'a, Message> {
    ui::slot(app.chat.pictures.dropping.then(|| {
        container(ui::drop_target(t!("chat-image-drop")))
            .padding(space::XS)
            .into()
    }))
}

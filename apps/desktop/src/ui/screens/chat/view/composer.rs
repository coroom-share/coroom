use super::*;
use iced_widget::column;

pub(super) const EDITOR_PADDING_Y: f32 = 8.0;

pub(super) fn composer(app: &App, look: Look) -> Element<'_, Message> {
    let chat = &app.chat;
    let ready = chat.ready;
    let mut editor = iced_widget::text_editor(&chat.draft)
        .id(INPUT_ID)
        .placeholder(if ready {
            t!("chat-enter-message")
        } else {
            t!("chat-waiting-keys-short")
        })
        .key_binding(key_binding)
        .height(Length::Shrink)
        .min_height(size::CONTROL - 2.0 * EDITOR_PADDING_Y)
        .max_height(120.0)
        .padding(Padding::from([EDITOR_PADDING_Y, 10.0]))
        .size(type_size::BODY)
        .wrapping(Wrapping::WordOrGlyph)
        .class(match look.surface {
            Surface::Overlay => EditorClass::Overlay,
            Surface::Window => EditorClass::Normal,
        });
    if ready {
        editor = editor.on_action(|action| Message::Chat(Msg::Edit(action)));
    }
    let draft = chat.draft.text();
    let empty = draft.trim().is_empty();
    let send = ui::with_tooltip(
        button(center(icon_with(
            Icon::Send,
            18.0,
            if ready && !empty {
                SvgClass::OnAccent
            } else {
                SvgClass::Secondary
            },
        )))
        .width(Length::Fixed(size::CONTROL))
        .height(Length::Fixed(size::CONTROL))
        .padding(0)
        .class(ButtonClass::Primary)
        .on_press_maybe((ready && !empty).then_some(Message::Chat(Msg::Send))),
        t!("chat-send"),
    );
    let mut content = column![
        row![editor, send]
            .spacing(space::XS)
            .align_y(Alignment::End)
    ]
    .spacing(space::XXS);
    let chars = draft.trim_end_matches('\n').chars().count();
    let mut notes = row![].spacing(space::XS).align_y(Alignment::Center);
    let mut any = false;
    if let Some(error) = &chat.error {
        any = true;
        notes = notes.push(
            row![
                icon_with(Icon::CircleAlert, 14.0, SvgClass::Tone(Tone::Error)),
                text(error.as_str())
                    .size(type_size::CAPTION)
                    .class(match look.surface {
                        Surface::Overlay => TextClass::Overlay,
                        Surface::Window => TextClass::Tone(Tone::Error),
                    })
                    .wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        );
    } else if chat.composing && look.surface == Surface::Overlay {
        any = true;
        notes = notes.push(
            text(t!("chat-keys-field"))
                .size(type_size::CAPTION)
                .class(look.secondary())
                .width(Length::Fill),
        );
    } else {
        notes = notes.push(ui::fill());
    }
    if chars >= COUNTER_FROM {
        any = true;
        let over = chars > CHAT_TEXT_MAX_CHARS;
        notes = notes.push(
            text(t!("chat-counter", count = chars, max = CHAT_TEXT_MAX_CHARS))
                .size(type_size::CAPTION)
                .font(coroom_ui::font::MONO)
                .class(if over {
                    TextClass::Tone(Tone::Error)
                } else {
                    look.secondary()
                }),
        );
    }
    if any {
        content = content.push(notes);
    }
    container(content)
        .padding(Padding::from([space::S, space::S]))
        .width(Length::Fill)
        .into()
}

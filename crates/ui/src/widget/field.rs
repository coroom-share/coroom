use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

use iced_core::{Alignment, Padding};
use iced_widget::{column, row, text, text_input};

use super::caption;
use crate::Element;
use crate::font::{MONO, SEMIBOLD, UI};
use crate::icon::{Icon, icon_with};
use crate::style::{InputClass, SvgClass, TextClass};
use crate::theme::Tone;
use crate::tokens::text as type_size;

#[derive(Debug, Clone)]
pub struct Field<'a, M> {
    label: &'a str,
    placeholder: &'a str,
    value: Cow<'a, str>,
    on_input: Option<fn(String) -> M>,
    on_submit: Option<M>,
    error: Option<&'a str>,
    hint: Option<&'a str>,
    secure: bool,
    id: Option<iced_widget::Id>,
    monospace: bool,
}

pub fn field<'a, M: Clone + 'a>(label: &'a str, value: impl Into<Cow<'a, str>>) -> Field<'a, M> {
    Field {
        label,
        placeholder: "",
        value: value.into(),
        on_input: None,
        on_submit: None,
        error: None,
        hint: None,
        secure: false,
        id: None,
        monospace: false,
    }
}

impl<'a, M: Clone + 'a> Field<'a, M> {
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = placeholder;
        self
    }

    pub fn on_input(mut self, on_input: fn(String) -> M) -> Self {
        self.on_input = Some(on_input);
        self
    }

    pub fn on_submit(mut self, message: Option<M>) -> Self {
        self.on_submit = message;
        self
    }

    pub fn error(mut self, error: Option<&'a str>) -> Self {
        self.error = error;
        self
    }

    pub fn hint(mut self, hint: Option<&'a str>) -> Self {
        self.hint = hint;
        self
    }

    pub fn secure(mut self, secure: bool) -> Self {
        self.secure = secure;
        self
    }

    pub fn id(mut self, id: impl Into<iced_widget::Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn monospace(mut self) -> Self {
        self.monospace = true;
        self
    }
}

impl<'a, M: Clone + 'a> From<Field<'a, M>> for Element<'a, M> {
    fn from(field: Field<'a, M>) -> Self {
        let mut input = text_input(field.placeholder, &field.value)
            .padding(Padding::from([8.0, 12.0]))
            .size(type_size::BODY)
            .font(if field.monospace { MONO } else { UI })
            .secure(field.secure)
            .class(if field.error.is_some() {
                InputClass::Invalid
            } else {
                InputClass::Normal
            });
        if let Some(on_input) = field.on_input {
            input = input.on_input(on_input);
        }
        if let Some(message) = field.on_submit {
            input = input.on_submit(message);
        }
        if let Some(id) = field.id {
            input = input.id(id);
        }
        let error = field.error.map(|error| {
            let mut hasher = DefaultHasher::new();
            error.hash(&mut hasher);
            hasher.finish()
        });
        let mut out = column![
            text(field.label)
                .size(type_size::SECONDARY)
                .font(SEMIBOLD)
                .class(TextClass::Secondary),
            crate::animate::Shake::new(input, error)
        ]
        .spacing(6);
        if let Some(error) = field.error {
            out = out.push(
                row![
                    icon_with(Icon::CircleAlert, 14.0, SvgClass::Tone(Tone::Error)),
                    text(error)
                        .size(type_size::SECONDARY)
                        .class(TextClass::Tone(Tone::Error))
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        } else if let Some(hint) = field.hint {
            out = out.push(caption(hint));
        }
        out.into()
    }
}

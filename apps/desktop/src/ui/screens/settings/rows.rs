use super::*;
use iced_widget::column;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applies {
    Now,
    NextRoom,
    OnJoin,
}

impl Applies {
    pub const ALL: [Applies; 3] = [Applies::Now, Applies::NextRoom, Applies::OnJoin];

    pub fn label(self) -> &'static str {
        match self {
            Applies::Now => t!("settings-moment"),
            Applies::NextRoom => t!("settings-in-next-room"),
            Applies::OnJoin => t!("settings-join"),
        }
    }

    pub(super) fn when(self) -> tag::When {
        match self {
            Applies::Now => tag::When::Live,
            Applies::NextRoom | Applies::OnJoin => tag::When::Later,
        }
    }

    pub fn of_video(option: VideoOption) -> Applies {
        match Video::when(option) {
            When::Live => Applies::Now,
            When::NextRoom => Applies::NextRoom,
        }
    }
}

pub fn when_column<'a>(applies: Applies) -> Element<'a, Message> {
    let labels = Applies::ALL.map(|applies| (applies.when(), applies.label()));
    tag::column(&labels, Some((applies.when(), applies.label())))
}

pub fn row_id(title: &str) -> Id {
    Id::from(format!("{ROW_ID}{title}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Density {
    Setting,
    Table,
}

impl Density {
    pub(super) fn padding(self) -> Padding {
        let vertical = match self {
            Density::Setting => 10.0,
            Density::Table => 6.0,
        };
        Padding::from([vertical, space::M])
    }

    pub(super) fn text_min(self) -> f32 {
        match self {
            Density::Setting => 220.0,
            Density::Table => 120.0,
        }
    }
}

pub(super) const HELP_WIDTH: f32 = 540.0;

pub(super) const GROUP_GAP: f32 = space::XL;

pub(super) fn groups<'a>(groups: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    Column::with_children(groups).spacing(GROUP_GAP).into()
}

pub(super) fn setting<'a>(
    title: impl Into<std::borrow::Cow<'a, str>>,
    below: Option<Element<'a, Message>>,
    applies: Option<Applies>,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    line(
        title,
        None,
        applies.map(applies_tag),
        below,
        control.into(),
        Density::Setting,
    )
}

pub(super) fn applies_tag<'a>(applies: Applies) -> Element<'a, Message> {
    tag::tag(applies.when(), applies.label())
}

pub(super) fn line<'a>(
    title: impl Into<std::borrow::Cow<'a, str>>,
    leading: Option<Element<'a, Message>>,
    mark: Option<Element<'a, Message>>,
    below: Option<Element<'a, Message>>,
    control: Element<'a, Message>,
    density: Density,
) -> Element<'a, Message> {
    let title = title.into();
    let id = row_id(&title);
    let mut heading = Row::new()
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .push(ui::body(title));
    if let Some(mark) = mark {
        heading = heading.push(mark);
    }
    let mut texts = column![heading].spacing(2);
    if let Some(below) = below {
        texts = texts.push(below);
    }
    let mut line = Row::new().spacing(space::M).align_y(Alignment::Center);
    if let Some(leading) = leading {
        line = line.push(leading);
    }
    let body = beside::Beside::new(texts.width(Length::Fill), control, density.text_min());
    container(line.push(body).padding(density.padding()))
        .id(id)
        .width(Length::Fill)
        .into()
}

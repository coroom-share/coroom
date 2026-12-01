pub mod animate;
pub mod avatar;
pub mod beak;
pub mod editor;
pub mod font;
pub mod icon;
pub mod motion;
pub mod release;
pub mod scroll;
pub mod selectable;
pub mod slot;
pub mod sound;
pub mod style;
pub mod tag;
pub mod theme;
pub mod tokens;
pub mod widget;

pub use style::Theme;

pub type Renderer = iced_widget::Renderer;

pub type Element<'a, M> = iced_core::Element<'a, M, Theme, Renderer>;

use super::*;
use crate::ui::shots::{base, signed_in};
use coroom_ui::font::Fonts;
use coroom_ui::theme::Mode;

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|token| token.eq_ignore_ascii_case(word))
}

mod report;
mod route;

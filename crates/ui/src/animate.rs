#[macro_use]
mod delegate;

mod animated;
mod button;
mod collapse;
mod count;
mod segments;
mod shake;
mod shift;
mod switch;
mod tone_fade;

#[cfg(test)]
mod tests;

pub use animated::Animated;
pub use button::{AnimatedButton, button};
pub use collapse::Collapse;
pub use count::Count;
pub use segments::Segments;
pub use shake::Shake;
pub use shift::Shift;
pub use switch::Switch;
pub use tone_fade::ToneFade;

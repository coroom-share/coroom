use coroom_ui::{Element, Theme};

use crate::Msg;

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}

pub fn headless() -> Option<coroom_ui::Renderer> {
    use iced_core::renderer::Headless;
    let opened = std::panic::catch_unwind(|| {
        block_on(<coroom_ui::Renderer as Headless>::new(
            iced_core::Font::DEFAULT,
            iced_core::Pixels(14.0),
            None,
        ))
    });
    match opened {
        Ok(Some(renderer)) => Some(renderer),
        Ok(None) => {
            eprintln!("no pixel test: there is no graphics adapter");
            None
        }
        Err(_) => {
            eprintln!(
                "no pixel test: this build has no wgpu backend \
                 (run it with --workspace or with -p coroom-render)"
            );
            None
        }
    }
}

pub fn paint(
    renderer: &mut coroom_ui::Renderer,
    theme: &Theme,
    mut element: Element<'_, Msg>,
    side: u32,
) -> Vec<u8> {
    use iced_core::renderer::Headless;
    use iced_core::{Renderer as _, Size, layout, mouse, renderer, widget};

    let size = Size::new(side as f32, side as f32);
    let bounds = iced_core::Rectangle::with_size(size);
    let mut tree = widget::Tree::new(&element);
    let node =
        element
            .as_widget_mut()
            .layout(&mut tree, renderer, &layout::Limits::new(Size::ZERO, size));
    renderer.reset(bounds);
    element.as_widget().draw(
        &tree,
        renderer,
        theme,
        &renderer::Style {
            text_color: theme.text_color(),
        },
        iced_core::Layout::new(&node),
        mouse::Cursor::Unavailable,
        &bounds,
    );
    let pixels = Headless::screenshot(renderer, Size::new(side, side), 1.0, theme.background());
    assert_eq!(pixels.len(), (side * side * 4) as usize);
    pixels
}

fn off_background(pixels: &[u8]) -> Vec<u8> {
    let background = [pixels[0], pixels[1], pixels[2]];
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| {
            (0..3)
                .map(|channel| pixel[channel].abs_diff(background[channel]))
                .max()
                .unwrap_or(0)
        })
        .collect()
}

pub fn mask(pixels: &[u8]) -> Vec<bool> {
    off_background(pixels)
        .into_iter()
        .map(|distance| distance > 24)
        .collect()
}

pub fn filled_mask(pixels: &[u8], side: usize, inside: (usize, usize)) -> Vec<bool> {
    let distances = off_background(pixels);
    let full = distances[inside.1 * side + inside.0];
    assert!(
        full > 48,
        "the fill stands out from the background ({full})"
    );
    distances
        .into_iter()
        .map(|distance| distance > full / 2)
        .collect()
}

pub fn cut_corners(mask: &[bool], side: usize, corner: usize) -> [usize; 4] {
    let outside = |xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
        ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
            .filter(|(x, y)| !mask[y * side + x])
            .count()
    };
    [
        outside(0..corner, 0..corner),
        outside(side - corner..side, 0..corner),
        outside(side - corner..side, side - corner..side),
        outside(0..corner, side - corner..side),
    ]
}

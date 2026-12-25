use std::borrow::Cow;
use std::ops::Range;

use gif::DisposalMethod;

use super::raster::Raster;

pub(super) struct Canvas {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
    saved: Vec<u8>,
    shown: Option<(Area, DisposalMethod)>,
}

#[derive(Clone, Copy)]
struct Area {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Canvas {
    pub(super) fn new(width: u16, height: u16) -> Self {
        let (width, height) = (usize::from(width), usize::from(height));
        Self {
            width,
            height,
            rgba: vec![0; width * height * 4],
            saved: Vec::new(),
            shown: None,
        }
    }

    pub(super) fn clear(&mut self) {
        self.rgba.fill(0);
        self.shown = None;
    }

    pub(super) fn raster(&self) -> Raster<'_> {
        Raster {
            width: self.width as u32,
            height: self.height as u32,
            alpha: true,
            data: Cow::Borrowed(&self.rgba),
        }
    }

    pub(super) fn pixels(&self) -> usize {
        self.width * self.height
    }

    pub(super) fn show(&mut self, frame: &gif::Frame<'_>, indices: &[u8], global: &[u8]) {
        self.dispose();
        let left = usize::from(frame.left).min(self.width);
        let top = usize::from(frame.top).min(self.height);
        let area = Area {
            left,
            top,
            width: usize::from(frame.width).min(self.width - left),
            height: usize::from(frame.height).min(self.height - top),
        };
        if frame.dispose == DisposalMethod::Previous {
            self.saved.clear();
            self.saved.reserve_exact(area.width * area.height * 4);
            for row in self.rows(area) {
                self.saved.extend_from_slice(&self.rgba[row]);
            }
        }
        self.shown = Some((area, frame.dispose));
        let lines = indices.chunks_exact(usize::from(frame.width).max(1));
        self.draw(area, lines, colours(frame, global));
    }

    fn dispose(&mut self) {
        match self.shown.take() {
            Some((area, DisposalMethod::Background)) => {
                for row in self.rows(area) {
                    self.rgba[row].fill(0);
                }
            }
            Some((area, DisposalMethod::Previous)) => {
                let saved = self.saved.chunks_exact((area.width * 4).max(1));
                for (row, saved) in self.rows(area).zip(saved) {
                    self.rgba[row].copy_from_slice(saved);
                }
            }
            _ => {}
        }
    }

    fn draw<'a>(
        &mut self,
        area: Area,
        lines: impl Iterator<Item = &'a [u8]>,
        colours: [[u8; 4]; 256],
    ) {
        for (row, line) in self.rows(area).zip(lines) {
            let (pixels, _) = self.rgba[row].as_chunks_mut::<4>();
            for (pixel, &index) in pixels.iter_mut().zip(line) {
                let colour = colours[usize::from(index)];
                if colour[3] != 0 {
                    *pixel = colour;
                }
            }
        }
    }

    fn rows(&self, area: Area) -> impl Iterator<Item = Range<usize>> + use<> {
        let stride = self.width * 4;
        let start = area.top * stride + area.left * 4;
        (0..area.height).map(move |row| {
            let start = start + row * stride;
            start..start + area.width * 4
        })
    }
}

fn colours(frame: &gif::Frame<'_>, global: &[u8]) -> [[u8; 4]; 256] {
    let mut colours = [[0, 0, 0, u8::MAX]; 256];
    let (palette, _) = frame.palette.as_deref().unwrap_or(global).as_chunks::<3>();
    for (colour, &[r, g, b]) in colours.iter_mut().zip(palette) {
        *colour = [r, g, b, u8::MAX];
    }
    if let Some(clear) = frame.transparent {
        colours[usize::from(clear)] = [0; 4];
    }
    colours
}

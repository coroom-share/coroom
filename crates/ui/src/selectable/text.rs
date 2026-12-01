use std::ops::Range;

use iced_core::text::{Alignment, Paragraph, Shaping, Span, Text};
use iced_core::{Font, Size, alignment};

use super::state::{Para, Piece, Shape};

pub(super) fn bounds(width: f32) -> Size {
    Size::new(width, f32::INFINITY)
}

pub(super) fn shape_line(content: &str, pieces: &[Piece], shape: Shape) -> Para {
    let mut spans: Vec<Span<'_, (), Font>> = pieces
        .iter()
        .map(|piece| {
            let span = Span::new(&content[piece.range.clone()]);
            match (piece.link, shape.link_color) {
                (Some(_), Some(color)) => span.color(color),
                _ => span,
            }
        })
        .collect();
    if spans.is_empty() {
        spans.push(Span::new(" "));
    }
    Para::with_spans(Text {
        content: spans.as_slice(),
        bounds: bounds(shape.width),
        size: shape.size,
        line_height: shape.line_height,
        font: shape.font,
        align_x: Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: shape.wrapping,
    })
}

pub(super) fn line_ranges(content: &str) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, _) in content.match_indices('\n') {
        let end = if content[..index].ends_with('\r') {
            index - 1
        } else {
            index
        };
        lines.push(start..end);
        start = index + 1;
    }
    lines.push(start..content.len());
    lines
}

pub(super) fn ordered(a: usize, b: usize) -> Option<Range<usize>> {
    (a != b).then(|| a.min(b)..a.max(b))
}

pub(super) fn clip(selection: Option<Range<usize>>, line: &Range<usize>) -> Option<Range<usize>> {
    let selection = selection?;
    let start = selection.start.max(line.start);
    let end = selection.end.min(line.end);
    (start < end).then_some(start..end)
}

pub(super) fn pieces(
    line: &Range<usize>,
    links: &[(Range<usize>, String)],
    selected: Option<Range<usize>>,
) -> Vec<Piece> {
    let mut cuts = vec![line.start, line.end];
    for (range, _) in links {
        cuts.extend([range.start, range.end]);
    }
    if let Some(selected) = &selected {
        cuts.extend([selected.start, selected.end]);
    }
    cuts.retain(|cut| line.contains(cut) || *cut == line.end);
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|pair| {
            let range = pair[0]..pair[1];
            let link = links
                .iter()
                .position(|(link, _)| link.start <= range.start && range.end <= link.end);
            let selected = selected
                .as_ref()
                .is_some_and(|selected| selected.start <= range.start && range.end <= selected.end);
            Piece {
                range,
                link,
                selected,
            }
        })
        .collect()
}

pub(super) fn word_at(content: &str, offset: usize) -> Range<usize> {
    let offset = floor_boundary(content, offset);
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let start = content[..offset]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map_or(offset, |(index, _)| index);
    let end = content[offset..]
        .char_indices()
        .find(|(_, c)| !is_word(*c))
        .map_or(content.len(), |(index, _)| offset + index);
    if start < end {
        start..end
    } else {
        let next = content[offset..]
            .chars()
            .next()
            .map_or(offset, |c| offset + c.len_utf8());
        offset..next
    }
}

pub(super) fn line_at(content: &str, offset: usize) -> Range<usize> {
    line_ranges(content)
        .into_iter()
        .find(|line| offset <= line.end)
        .unwrap_or(0..content.len())
}

pub(super) fn floor_boundary(content: &str, mut offset: usize) -> usize {
    offset = offset.min(content.len());
    while !content.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

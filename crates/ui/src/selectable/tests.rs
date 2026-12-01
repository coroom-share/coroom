use super::text::{clip, line_at, line_ranges, ordered, pieces, word_at};

#[test]
fn lines_split_at_newlines_without_the_breaks() {
    assert_eq!(line_ranges("word"), vec![0..4]);
    assert_eq!(line_ranges("a\nbc\r\n\nd"), vec![0..1, 2..4, 6..6, 7..8]);
    assert_eq!(line_ranges("a\n"), vec![0..1, 2..2]);
    assert_eq!(line_ranges(""), vec![0..0]);
}

#[test]
fn selection_is_ordered_and_empty_when_collapsed() {
    assert_eq!(ordered(5, 2), Some(2..5));
    assert_eq!(ordered(2, 5), Some(2..5));
    assert_eq!(ordered(3, 3), None);
}

#[test]
fn selection_is_clipped_to_each_line() {
    assert_eq!(clip(Some(2..9), &(0..4)), Some(2..4));
    assert_eq!(clip(Some(2..9), &(5..12)), Some(5..9));
    assert_eq!(clip(Some(2..4), &(5..12)), None);
    assert_eq!(clip(None, &(0..4)), None);
}

#[test]
fn pieces_split_at_links_and_selection() {
    let links = vec![(4..23, "https://example.com".to_owned())];
    let got = pieces(&(0..26), &links, Some(2..10));
    let want = [
        (0..2, None, false),
        (2..4, None, true),
        (4..10, Some(0), true),
        (10..23, Some(0), false),
        (23..26, None, false),
    ];
    assert_eq!(got.len(), want.len());
    for (piece, (range, link, selected)) in got.iter().zip(want) {
        assert_eq!(piece.range, range);
        assert_eq!(piece.link, link);
        assert_eq!(piece.selected, selected);
    }
}

#[test]
fn pieces_of_a_line_ignore_links_of_other_lines() {
    let links = vec![(10..15, "https://example.com".to_owned())];
    let got = pieces(&(0..5), &links, None);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].range, 0..5);
    assert_eq!(got[0].link, None);
    assert!(pieces(&(6..6), &links, None).is_empty());
}

#[test]
fn double_click_selects_the_word() {
    let text = "«playing right_now?";
    let playing = text.find('p').unwrap();
    assert_eq!(&text[word_at(text, playing + 3)], "playing");
    assert_eq!(&text[word_at(text, playing)], "playing");
    assert_eq!(&text[word_at(text, text.find('y').unwrap())], "playing");
    assert_eq!(&text[word_at(text, text.find('r').unwrap())], "right_now");
    assert_eq!(&text[word_at(text, 0)], "«");
    assert_eq!(&"a  b"[word_at("a  b", 2)], " ");
    assert_eq!(&text[word_at(text, text.find(' ').unwrap())], "playing");
    assert_eq!(word_at(text, text.len()), text.len()..text.len());
    assert_eq!(&text[word_at(text, 1)], "«");
}

#[test]
fn triple_click_selects_the_line() {
    let text = "one\ntwo three\nfour";
    assert_eq!(&text[line_at(text, 5)], "two three");
    assert_eq!(&text[line_at(text, 3)], "one");
    assert_eq!(&text[line_at(text, text.len())], "four");
}

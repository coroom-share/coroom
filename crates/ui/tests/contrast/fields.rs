use coroom_ui::Theme;
use coroom_ui::editor::EditorClass;
use coroom_ui::style::InputClass;
use coroom_ui::theme::{AA, AA_LARGE, contrast};
use iced_widget::{pick_list, text_editor, text_input};

use crate::{check, fill, flat, over, planes, videos};

pub fn placeholders(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    for (status, name) in [
        (text_input::Status::Active, "field"),
        (text_input::Status::Hovered, "hovered field"),
        (text_input::Status::Disabled, "disabled field"),
    ] {
        let style = <Theme as text_input::Catalog>::style(theme, &InputClass::Normal, status);
        let ground = fill(style.background, p.card);
        if status == text_input::Status::Disabled {
            assert_eq!(style.placeholder.a, 0.0, "{name}: no placeholder");
            let value = flat(style.value, ground);
            check(failures, &p, &format!("value/{name}"), value, ground, AA);
            continue;
        }
        let placeholder = flat(style.placeholder, ground);
        check(
            failures,
            &p,
            &format!("placeholder/{name}"),
            placeholder,
            ground,
            AA,
        );
        let value = contrast(flat(style.value, ground), ground);
        let example = contrast(placeholder, ground);
        if value < 2.0 * example {
            failures.push(format!(
                "{:?} {:?}: the placeholder ({example:.1}:1) is confused with the value \
                 ({value:.1}:1)",
                p.mode, p.accent
            ));
        }
    }
}

pub fn borders(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let input = |class: InputClass, status| {
        <Theme as text_input::Catalog>::style(theme, &class, status).border
    };
    let editor =
        |status| <Theme as text_editor::Catalog>::style(theme, &EditorClass::Normal, status).border;
    let select = |status| <Theme as pick_list::Catalog>::style(theme, &(), status).border;
    let field = |status| input(InputClass::Normal, status);
    let resting = [
        ("field", field(text_input::Status::Active)),
        ("hovered field", field(text_input::Status::Hovered)),
        ("disabled field", field(text_input::Status::Disabled)),
        ("editor", editor(text_editor::Status::Active)),
        ("hovered editor", editor(text_editor::Status::Hovered)),
        ("disabled editor", editor(text_editor::Status::Disabled)),
        ("select", select(pick_list::Status::Active)),
        ("hovered select", select(pick_list::Status::Hovered)),
    ];
    let focused = [
        (
            "field",
            field(text_input::Status::Focused { is_hovered: false }),
        ),
        (
            "editor",
            editor(text_editor::Status::Focused { is_hovered: false }),
        ),
        (
            "select",
            select(pick_list::Status::Opened { is_hovered: false }),
        ),
    ];
    for (name, plane) in planes(&p) {
        for (control, border) in resting {
            assert!(border.width >= 1.0, "{control}: has a border");
            let color = flat(border.color, plane);
            check(
                failures,
                &p,
                &format!("border of {control}/{name}"),
                color,
                plane,
                AA_LARGE,
            );
        }
        for (control, border) in focused {
            let color = flat(border.color, plane);
            let what = format!("focus ring of {control}/{name}");
            check(failures, &p, &what, color, plane, AA_LARGE);
        }
    }
    let rest = field(text_input::Status::Active);
    for (control, border) in focused {
        assert_eq!(border.color, p.focus.color(), "{control}: accent ring");
        assert!(
            border.width > rest.width,
            "{control}: focus also differs from rest by its width"
        );
    }
    for status in [
        text_input::Status::Active,
        text_input::Status::Focused { is_hovered: false },
    ] {
        let invalid = input(InputClass::Invalid, status);
        assert_eq!(
            invalid.color,
            p.error.solid.color(),
            "the error, in its colour"
        );
        assert!(invalid.width > rest.width, "the error differs from rest");
    }
}

pub fn editors(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    for status in [text_editor::Status::Active, text_editor::Status::Hovered] {
        let style = <Theme as text_editor::Catalog>::style(theme, &EditorClass::Overlay, status);
        for (name, video) in videos(&p) {
            let panel = over(p.overlay, p.overlay_alpha, video);
            check(
                failures,
                &p,
                &format!("border of the editor over the video {status:?}/{name}"),
                flat(style.border.color, panel),
                panel,
                AA_LARGE,
            );
        }
    }
    for class in [EditorClass::Normal, EditorClass::Overlay] {
        let disabled =
            <Theme as text_editor::Catalog>::style(theme, &class, text_editor::Status::Disabled);
        assert_eq!(disabled.placeholder.a, 0.0, "{class:?}: no placeholder");
    }
}

pub fn outline(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    for (name, plane) in planes(&p).into_iter().chain([("rail", p.sidebar)]) {
        let what = format!("ticket dashes/{name}");
        check(failures, &p, &what, p.outline, plane, AA_LARGE);
    }
}

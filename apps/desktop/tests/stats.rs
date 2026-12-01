use coroom_desktop::l10n;
use coroom_desktop::t;
use coroom_desktop::ui::stats::*;

fn widest(forms: &[&str]) -> usize {
    forms
        .iter()
        .map(|form| form.chars().count())
        .max()
        .unwrap_or(0)
}

fn fits(text: &str, forms: &[&str]) -> bool {
    text.chars().count() <= widest(forms)
}

fn in_language(language: &str, id: &str, values: &[(&str, String)]) -> Option<String> {
    let bundle = l10n::bundle(language)?;
    l10n::render_with(&bundle, id, Some(&l10n::args(values)))
}

#[test]
fn numbers_use_the_decimal_mark_of_the_ui_language() {
    let d = t!("number-decimal");
    assert_eq!(number(1.25, 2), format!("1{d}25"));
    assert_eq!(number(3.0, 0), "3");
    assert_eq!(number(-0.5, 1), format!("-0{d}5"));
    assert_eq!(
        in_language("en", "number-decimal", &[]).as_deref(),
        Some(".")
    );
    assert_eq!(
        in_language("es", "number-decimal", &[]).as_deref(),
        Some(",")
    );
    let value = [("value", "34".to_owned())];
    assert_eq!(
        in_language("en", "number-percent", &value).as_deref(),
        Some("34%")
    );
    assert_eq!(
        in_language("es", "number-percent", &value).as_deref(),
        Some("34 %")
    );
}

#[test]
fn english_reads_a_decimal_point() {
    if l10n::system_language() == "en" {
        assert_eq!(kbps(9_500.0), "9.5 Mbit/s");
        assert_eq!(bytes(12_400_000_000), "12.40 GB");
        assert_eq!(percent(34.0), "34.0%");
    }
}

#[test]
fn the_widest_forms_are_real_forms() {
    let spanish = |text: String| text.replace(t!("number-decimal"), ",");
    assert_eq!([ms(88.8), ms(888.0)].map(spanish), MS_WIDEST);
    assert_eq!(
        [kbps(888.0), kbps(88_800.0), kbps(888_000.0)].map(spanish),
        KBPS_WIDEST
    );
    assert!(fits(&percent(88.8), &PERCENT_WIDEST));
    assert_eq!(latency(888.0).0, LATENCY_WIDEST);
    assert_eq!(clock(599).chars().count(), CLOCK_WIDEST.chars().count());
}

#[test]
fn every_figure_fits_its_widest_form() {
    for tenth in 0..10_000 {
        let value = f64::from(tenth) / 10.0;
        assert!(fits(&ms(value), &MS_WIDEST), "{value}");
        if value < 100.0 {
            assert!(fits(&percent(value), &PERCENT_WIDEST), "{value}");
        }
    }
    for kbit in (0..1000).chain((1000..99_900).step_by(100)) {
        let value = f64::from(kbit);
        assert!(fits(&kbps(value), &KBPS_WIDEST), "{value}");
    }
    for kbit in (100_000..1_000_000).step_by(1000) {
        assert!(fits(&kbps(f64::from(kbit)), &KBPS_WIDEST), "{kbit}");
    }
    for rtt in 0..1000 {
        assert!(fits(&latency(f64::from(rtt)).0, &[LATENCY_WIDEST]));
    }
    for seconds in 0..600 {
        assert!(fits(&clock(seconds), &[CLOCK_WIDEST]), "{seconds}");
    }
    for seconds in (0..100 * 3600).step_by(7) {
        assert!(
            fits(&elapsed(seconds), &[elapsed_widest(seconds)]),
            "{seconds}"
        );
    }
}

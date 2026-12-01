use coroom_desktop::l10n;

fn render(language: &str, id: &str, values: &[(&str, String)]) -> Option<String> {
    let bundle = l10n::bundle(language)?;
    l10n::render_with(&bundle, id, Some(&l10n::args(values)))
}

#[test]
fn the_brand_is_written_coroom() {
    assert_eq!(coroom_desktop::ui::runner::TITLE, "Coroom");
    for (language, sources) in l10n::CATALOGS {
        let lower: Vec<&str> = sources
            .iter()
            .flat_map(|source| source.lines())
            .filter_map(|line| line.split_once(" = ").map(|(_, value)| value))
            .filter(|value| {
                value
                    .split([' ', '(', '«', '“', '¿', '¡'])
                    .any(|word| word.trim_end_matches(|c: char| !c.is_alphanumeric()) == "coroom")
            })
            .collect();
        assert!(lower.is_empty(), "{language}: {}", lower.join("\n"));
    }
}

#[test]
fn quality_words_are_translated() {
    for (level, en, es) in [("good", "Good", "Buena"), ("fair", "Fair", "Aceptable")] {
        let id = format!("host-quality-{level}");
        assert_eq!(render("en", &id, &[]).as_deref(), Some(en));
        assert_eq!(render("es", &id, &[]).as_deref(), Some(es));
    }
    assert_eq!(
        render("es", "quality-description-good", &[]).as_deref(),
        Some("Ideal para acción, plataformas y cooperativo.")
    );
}

#[test]
fn one_thing_has_one_word_in_spain_spanish() {
    for language in ["en", "es"] {
        for (a, b) in [
            ("host-talking", "room-talking"),
            ("home-online-now", "friends-group-online"),
            ("home-room-live", "host-live"),
            ("host-profile-min-latency", "host-profile-min-latency-short"),
            ("host-profile-max-quality", "host-profile-max-quality-short"),
        ] {
            assert_eq!(
                render(language, a, &[]),
                render(language, b, &[]),
                "{language}: {a}"
            );
        }
    }
    assert_eq!(
        render("es", "settings-the-system-one", &[]),
        render("es", "settings-system", &[]),
        "the device pickers fit their narrow column"
    );
    let latin: Vec<&str> = l10n::sources("es")
        .iter()
        .flat_map(|source| source.lines())
        .filter(|line| {
            ["agreg", "primera libre"]
                .iter()
                .any(|word| line.to_lowercase().contains(word))
        })
        .collect();
    assert!(latin.is_empty(), "{}", latin.join("\n"));
}

#[test]
fn accent_names_are_translated_and_name_no_source() {
    assert_eq!(
        render("es", "settings-accent-green", &[]).as_deref(),
        Some("Verde")
    );
    let valor = [("valor", "azul".to_owned())];
    assert_eq!(
        render("es", "settings-accent-system", &valor).as_deref(),
        Some("Del sistema: azul (del escritorio)")
    );
}

use std::collections::{BTreeMap, BTreeSet};

use coroom_desktop::l10n;
use fluent_bundle::FluentResource;

fn catalog(language: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for source in l10n::sources(language) {
        for (id, variables) in l10n::messages(source) {
            assert!(
                out.insert(id.clone(), variables).is_none(),
                "{language}: `{id}` repeated"
            );
        }
    }
    out
}

fn render(language: &str, id: &str, values: &[(&str, String)]) -> Option<String> {
    let bundle = l10n::bundle(language)?;
    l10n::render_with(&bundle, id, Some(&l10n::args(values)))
}

#[test]
fn every_catalog_parses_and_builds() {
    assert_eq!(l10n::SOURCE_LANGUAGE, "en");
    for (language, sources) in l10n::CATALOGS {
        assert_eq!(sources.len(), 16, "{language}");
        for (n, source) in sources.iter().enumerate() {
            assert!(
                FluentResource::try_new((*source).to_owned()).is_ok(),
                "{language} catalog {n} has syntax errors"
            );
        }
        assert!(catalog(language).len() > 300, "{language}");
        assert!(l10n::bundle(language).is_some(), "{language}");
    }
}

#[test]
fn every_translation_has_the_source_ids_and_variables() {
    let source = catalog(l10n::SOURCE_LANGUAGE);
    for (language, _) in l10n::CATALOGS {
        let translation = catalog(language);
        let mut problems = Vec::new();
        for (id, variables) in &source {
            match translation.get(id) {
                None => problems.push(format!("{language}: `{id}` missing")),
                Some(found) if found != variables => problems.push(format!(
                    "{language}: `{id}` uses {found:?}, the source uses {variables:?}"
                )),
                Some(_) => {}
            }
        }
        problems.extend(
            translation
                .keys()
                .filter(|id| !source.contains_key(*id))
                .map(|id| format!("{language}: `{id}` is not in the source")),
        );
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}

#[test]
fn the_source_catalog_is_english() {
    let spanish = |text: &str| text.chars().any(|c| "áéíóúüñÁÉÍÓÚÜÑ¿¡«»".contains(c));
    let loose: Vec<String> = l10n::sources(l10n::SOURCE_LANGUAGE)
        .iter()
        .flat_map(|source| source.lines())
        .filter(|line| spanish(line))
        .map(str::to_owned)
        .collect();
    assert!(loose.is_empty(), "{}", loose.join("\n"));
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
fn message_ids_are_english() {
    const SPANISH: &str = "de la el los las del que sala mando mandos anfitrion invitado ajustes ayuda titulo texto detalle pantalla sin con para por una teclado raton voz equipo servidor cuenta disponible motivo vista rechazo portapapeles pequena animaciones reconectando";
    let spanish: Vec<String> = catalog(l10n::SOURCE_LANGUAGE)
        .into_keys()
        .filter(|id| {
            id.split('-')
                .any(|word| SPANISH.split(' ').any(|es| es == word))
        })
        .collect();
    assert!(spanish.is_empty(), "{}", spanish.join("\n"));
}

#[test]
fn controllers_are_given_to_players_not_slots() {
    for (language, word) in [("en", "slot"), ("es", "ranura")] {
        let found: Vec<&str> = l10n::sources(language)
            .iter()
            .flat_map(|source| source.lines())
            .filter(|line| {
                line.split_once(" = ").is_some_and(|(_, value)| {
                    value
                        .split('{')
                        .map(|part| part.split_once('}').map_or(part, |(_, text)| text))
                        .flat_map(|text| text.split(|c: char| !c.is_alphanumeric()))
                        .any(|w| w.to_lowercase().trim_end_matches('s') == word)
                })
            })
            .collect();
        assert!(found.is_empty(), "{language}: {}", found.join("\n"));
    }
}

#[test]
fn messages_render_without_isolation_marks() {
    for (language, _) in l10n::CATALOGS {
        let bundle = l10n::bundle(language).expect("bundle");
        for (id, variables) in catalog(language) {
            let values: Vec<(&str, String)> = variables
                .iter()
                .map(|name| (name.as_str(), "1".to_owned()))
                .collect();
            let text = l10n::render_with(&bundle, &id, Some(&l10n::args(&values)));
            let text = text.unwrap_or_else(|| panic!("{language}: `{id}` does not render"));
            assert!(
                !text.contains('\u{2068}') && !text.contains('\u{2069}'),
                "{language}: `{id}`"
            );
        }
    }
}

#[test]
fn texts_render_in_english_and_spanish() {
    assert_eq!(render("en", "app-home", &[]).as_deref(), Some("Home"));
    assert_eq!(render("es", "app-home", &[]).as_deref(), Some("Inicio"));
    let name = [("name", "Bea".to_owned())];
    assert_eq!(
        render("es", "home-invite-title", &name).as_deref(),
        Some("Bea te invita a su sala")
    );
    assert!(render("en", "home-invite-title", &name).is_some_and(|text| text.contains("Bea")));
    assert_eq!(
        coroom_desktop::l10n::format("does-not-exist", &[]),
        "does-not-exist"
    );
    assert!(std::ptr::eq(
        coroom_desktop::t!("app-home"),
        coroom_desktop::t!("app-home")
    ));
}

#[test]
fn the_system_locale_picks_spanish_and_anything_else_falls_back_to_english() {
    for (locale, language) in [
        (Some("es_ES.UTF-8"), "es"),
        (Some("es"), "es"),
        (Some("es-MX"), "es"),
        (Some("ES_ar@euro"), "es"),
        (Some("en_US.UTF-8"), "en"),
        (Some("fr_FR.UTF-8"), "en"),
        (Some("C"), "en"),
        (Some("POSIX"), "en"),
        (Some(""), "en"),
        (None, "en"),
    ] {
        assert_eq!(l10n::language_of(locale), language, "{locale:?}");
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

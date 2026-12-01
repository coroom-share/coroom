use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, OnceLock, PoisonError};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
use unic_langid::LanguageIdentifier;

pub const SOURCE_LANGUAGE: &str = "en";

macro_rules! catalogs {
    ($($language:literal),+) => {
        &[$(($language, &[
            include_str!(concat!("../locales/", $language, "/coroom.ftl")),
            include_str!(concat!("../locales/", $language, "/coroom-2.ftl")),
            include_str!(concat!("../locales/", $language, "/home.ftl")),
            include_str!(concat!("../locales/", $language, "/host.ftl")),
            include_str!(concat!("../locales/", $language, "/host-2.ftl")),
            include_str!(concat!("../locales/", $language, "/room.ftl")),
            include_str!(concat!("../locales/", $language, "/chat.ftl")),
            include_str!(concat!("../locales/", $language, "/settings.ftl")),
            include_str!(concat!("../locales/", $language, "/settings-2.ftl")),
            include_str!(concat!("../locales/", $language, "/diagnostics.ftl")),
            include_str!(concat!("../locales/", $language, "/update.ftl")),
            include_str!(concat!("../locales/", $language, "/controllers.ftl")),
            include_str!(concat!("../locales/", $language, "/errors.ftl")),
            include_str!(concat!("../locales/", $language, "/warnings.ftl")),
            include_str!(concat!("../locales/", $language, "/room-notices.ftl")),
            include_str!(concat!("../locales/", $language, "/readiness.ftl")),
        ])),+]
    };
}

pub const CATALOGS: &[(&str, &[&str])] = catalogs!("en", "es");

#[macro_export]
macro_rules! t {
    ($id:literal) => {
        $crate::l10n::text($id)
    };
    ($id:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::l10n::format($id, &[$((stringify!($name), ($value).to_string())),+])
    };
}

struct Catalog {
    bundles: Vec<FluentBundle<FluentResource>>,
    cache: Mutex<HashMap<&'static str, &'static str>>,
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

pub fn sources(language: &str) -> &'static [&'static str] {
    CATALOGS
        .iter()
        .find(|(code, _)| *code == language)
        .map_or(&[], |(_, sources)| sources)
}

pub fn bundle(language: &str) -> Option<FluentBundle<FluentResource>> {
    let id: LanguageIdentifier = language.parse().ok()?;
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    bundle.set_use_isolating(false);
    for source in sources(language) {
        let resource = FluentResource::try_new((*source).to_owned()).ok()?;
        bundle.add_resource(resource).ok()?;
    }
    Some(bundle)
}

pub fn language_of(locale: Option<&str>) -> &'static str {
    let wanted = locale
        .filter(|value| !value.is_empty() && *value != "C" && *value != "POSIX")
        .and_then(|value| value.split(['_', '.', '@', '-']).next())
        .map(str::to_ascii_lowercase);
    CATALOGS
        .iter()
        .map(|(code, _)| *code)
        .find(|code| wanted.as_deref() == Some(*code))
        .unwrap_or(SOURCE_LANGUAGE)
}

pub fn system_language() -> &'static str {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|var| std::env::var(var).ok())
        .find(|value| !value.is_empty());
    language_of(locale.as_deref())
}

fn catalog() -> &'static Catalog {
    CATALOG.get_or_init(|| {
        let mut languages = vec![system_language(), SOURCE_LANGUAGE];
        languages.dedup();
        Catalog {
            bundles: languages.into_iter().filter_map(bundle).collect(),
            cache: Mutex::new(HashMap::new()),
        }
    })
}

pub fn render_with(
    bundle: &FluentBundle<FluentResource>,
    id: &str,
    args: Option<&FluentArgs<'_>>,
) -> Option<String> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, args, &mut errors);
    errors.is_empty().then(|| text.into_owned())
}

fn render(id: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
    catalog()
        .bundles
        .iter()
        .find_map(|bundle| render_with(bundle, id, args))
}

pub fn args(values: &[(&str, String)]) -> FluentArgs<'static> {
    let mut fluent = FluentArgs::new();
    for (name, value) in values {
        fluent.set(name.to_string(), value.clone());
    }
    fluent
}

pub fn text(id: &'static str) -> &'static str {
    let catalog = catalog();
    let mut cache = catalog.cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(text) = cache.get(id) {
        return text;
    }
    let text: &'static str = match render(id, None) {
        Some(text) => Box::leak(text.into_boxed_str()),
        None => id,
    };
    cache.insert(id, text);
    text
}

pub fn format(id: &str, values: &[(&str, String)]) -> String {
    render(id, Some(&args(values))).unwrap_or_else(|| id.to_owned())
}

pub fn messages(source: &str) -> BTreeMap<String, BTreeSet<String>> {
    let Ok(resource) = FluentResource::try_new(source.to_owned()) else {
        return BTreeMap::new();
    };
    resource
        .entries()
        .filter_map(|entry| match entry {
            Entry::Message(message) => {
                let mut names = BTreeSet::new();
                if let Some(value) = &message.value {
                    pattern_variables(value, &mut names);
                }
                Some((message.id.name.to_owned(), names))
            }
            _ => None,
        })
        .collect()
}

fn pattern_variables(pattern: &Pattern<&str>, names: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            expression_variables(expression, names);
        }
    }
}

fn expression_variables(expression: &Expression<&str>, names: &mut BTreeSet<String>) {
    match expression {
        Expression::Inline(inline) => inline_variables(inline, names),
        Expression::Select { selector, variants } => {
            inline_variables(selector, names);
            for variant in variants {
                pattern_variables(&variant.value, names);
            }
        }
    }
}

fn inline_variables(inline: &InlineExpression<&str>, names: &mut BTreeSet<String>) {
    match inline {
        InlineExpression::VariableReference { id } => {
            names.insert(id.name.to_owned());
        }
        InlineExpression::Placeable { expression } => expression_variables(expression, names),
        _ => {}
    }
}

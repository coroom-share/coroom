use std::borrow::Cow;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use iced_core::Font;
use iced_core::font::Weight;
use iced_widget::graphics::text::cosmic_text;
use iced_widget::graphics::text::cosmic_text::fontdb::Database;

#[cfg(test)]
mod tests;

pub const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.otf");

pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.otf");

pub const EMBEDDED_FAMILY: &str = "Inter";

pub const UI: Font = Font::DEFAULT;

pub const SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

pub const MONO: Font = Font::MONOSPACE;

pub const UI_FAMILIES: [&str; 7] = [
    "Adwaita Sans",
    "Cantarell",
    "Inter",
    "Noto Sans",
    "Segoe UI Variable Text",
    "Segoe UI",
    "Ubuntu",
];

pub const MONO_FAMILIES: [&str; 8] = [
    "Adwaita Mono",
    "Source Code Pro",
    "Noto Sans Mono",
    "JetBrains Mono",
    "Cascadia Mono",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fonts {
    pub family: &'static str,
    pub mono: Option<&'static str>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            family: EMBEDDED_FAMILY,
            mono: None,
        }
    }
}

static DESKTOP_FAMILY: OnceLock<String> = OnceLock::new();

impl Fonts {
    pub fn detect(desktop: Option<&str>) -> Self {
        let mut system = iced_widget::graphics::text::font_system()
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        system.load_font(Cow::Borrowed(INTER_REGULAR));
        system.load_font(Cow::Borrowed(INTER_SEMIBOLD));
        let db = system.raw().db_mut();
        adopt_embedded_inter(db);
        let has = |db: &Database, name: &str| {
            db.faces().any(|face| {
                face.families
                    .iter()
                    .any(|(family, _)| family.eq_ignore_ascii_case(name))
            })
        };
        let desktop = desktop
            .map(family_of)
            .filter(|name| !name.is_empty() && has(db, name))
            .map(|name| DESKTOP_FAMILY.get_or_init(|| name.to_owned()).as_str());
        let family = desktop
            .or_else(|| UI_FAMILIES.into_iter().find(|name| has(db, name)))
            .unwrap_or(EMBEDDED_FAMILY);
        let mono = MONO_FAMILIES.into_iter().find(|name| has(db, name));
        db.set_sans_serif_family(family);
        if let Some(mono) = mono {
            db.set_monospace_family(mono);
        }
        let drop = measure_cap_drop(system.raw());
        CAP_DROP.store(drop.to_bits(), Ordering::Relaxed);
        Self { family, mono }
    }

    pub fn is_embedded(&self) -> bool {
        self.family == EMBEDDED_FAMILY
    }
}

fn adopt_embedded_inter(db: &mut Database) {
    use cosmic_text::fontdb::{FaceInfo, ID, Language, Source};
    let embedded = |face: &FaceInfo| {
        matches!(face.source, Source::Binary(_)) && face.post_script_name.starts_with("Inter-")
    };
    let is_inter = |face: &FaceInfo| {
        face.families
            .iter()
            .any(|(family, _)| family.eq_ignore_ascii_case(EMBEDDED_FAMILY))
    };
    let system: Vec<ID> = db
        .faces()
        .filter(|face| !embedded(face) && is_inter(face))
        .map(|face| face.id)
        .collect();
    for id in system {
        db.remove_face(id);
    }
    let unnamed: Vec<FaceInfo> = db
        .faces()
        .filter(|face| embedded(face) && !is_inter(face))
        .cloned()
        .collect();
    for mut face in unnamed {
        db.remove_face(face.id);
        face.families.insert(
            0,
            (EMBEDDED_FAMILY.to_owned(), Language::English_UnitedStates),
        );
        db.push_face_info(face);
    }
}

static CAP_DROP: AtomicU32 = AtomicU32::new(0);

pub fn cap_drop() -> f32 {
    f32::from_bits(CAP_DROP.load(Ordering::Relaxed))
}

fn measure_cap_drop(system: &mut cosmic_text::FontSystem) -> f32 {
    use cosmic_text::fontdb::{Family, Query, Stretch, Style, Weight as DbWeight};
    let query = Query {
        families: &[Family::SansSerif],
        weight: DbWeight::SEMIBOLD,
        stretch: Stretch::Normal,
        style: Style::Normal,
    };
    let Some(id) = system.db().query(&query) else {
        return 0.0;
    };
    let Some(font) = system.get_font(id, DbWeight::SEMIBOLD) else {
        return 0.0;
    };
    let metrics = font.metrics();
    match metrics.cap_height {
        Some(cap) => cap_drop_of(metrics.ascent, metrics.descent, cap, metrics.units_per_em),
        None => 0.0,
    }
}

fn cap_drop_of(ascent: f32, descent: f32, cap: f32, units_per_em: u16) -> f32 {
    if units_per_em == 0 {
        return 0.0;
    }
    (ascent + descent - cap) / 2.0 / f32::from(units_per_em)
}

pub fn family_of(description: &str) -> &str {
    let first = description.split(',').next().unwrap_or_default().trim();
    match first.rsplit_once(' ') {
        Some((name, size)) if size.parse::<f32>().is_ok() => name.trim(),
        _ => first,
    }
}

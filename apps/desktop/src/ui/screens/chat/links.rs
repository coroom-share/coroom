pub(super) const COMMON_TLDS: &[&str] = &[
    "com", "org", "net", "io", "dev", "app", "gg", "tv", "me", "co", "es", "ar", "mx", "cl", "uy",
    "pe", "info", "edu", "gov", "eu", "de", "fr", "uk", "it", "pt", "br", "example",
];

pub fn link_target(word: &str) -> Option<String> {
    let lower = word.to_ascii_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = lower.strip_prefix(scheme) {
            return rest
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '[')
                .then(|| word.to_owned());
        }
    }
    if word.contains('@') || word.contains("://") {
        return None;
    }
    let (host, has_path) = match word.find(['/', '?', '#']) {
        Some(at) => (&word[..at], true),
        None => (word, false),
    };
    let host = host.split(':').next().unwrap_or(host);
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2
        || labels.iter().any(|label| {
            label.is_empty()
                || label.starts_with('-')
                || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
    {
        return None;
    }
    let tld = labels[labels.len() - 1].to_ascii_lowercase();
    if !(2..=24).contains(&tld.len()) || !tld.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    (has_path || labels.len() >= 3 || COMMON_TLDS.contains(&tld.as_str()))
        .then(|| format!("https://{word}"))
}

pub fn segments(text: &str) -> Vec<(&str, Option<String>)> {
    const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?', ')', ']', '}', '»', '"', '\''];
    const LEADING: &[char] = &['(', '[', '{', '«', '"', '\''];
    let mut out = Vec::new();
    let mut plain = 0;
    let mut word_start: Option<usize> = None;
    let mut words = Vec::new();
    for (at, c) in text.char_indices() {
        match (c.is_whitespace(), word_start) {
            (true, Some(start)) => {
                words.push((start, at));
                word_start = None;
            }
            (false, None) => word_start = Some(at),
            _ => {}
        }
    }
    if let Some(start) = word_start {
        words.push((start, text.len()));
    }
    for (start, end) in words {
        let word = &text[start..end];
        let trimmed = word.trim_end_matches(TRAILING);
        let core = trimmed.trim_start_matches(LEADING);
        let core_start = start + (trimmed.len() - core.len());
        if core.is_empty() {
            continue;
        }
        if let Some(url) = link_target(core) {
            if core_start > plain {
                out.push((&text[plain..core_start], None));
            }
            out.push((core, Some(url)));
            plain = core_start + core.len();
        }
    }
    if plain < text.len() {
        out.push((&text[plain..], None));
    }
    out
}

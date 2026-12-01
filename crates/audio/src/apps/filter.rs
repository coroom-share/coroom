use super::normalize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppFilter {
    AllExcept(Vec<String>),
    Only(Vec<String>),
}

impl AppFilter {
    pub fn includes(&self, key: &str) -> bool {
        let key = normalize(key);
        match self {
            AppFilter::AllExcept(excluded) => !excluded.iter().any(|k| normalize(k) == key),
            AppFilter::Only(included) => included.iter().any(|k| normalize(k) == key),
        }
    }
}

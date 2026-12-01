use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub path: PathBuf,
    pub old: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Journal {
    pub version: String,
    pub committed: bool,
    pub created: Vec<PathBuf>,
    pub entries: Vec<Entry>,
    pub leftovers: Vec<PathBuf>,
}

pub(crate) fn read_journal(dir: &Path) -> Option<Journal> {
    let text = fs::read(dir.join(JOURNAL)).ok()?;
    serde_json::from_slice(&text).ok()
}

pub(crate) fn write_journal(dir: &Path, journal: &Journal) -> Result<(), String> {
    let text = serde_json::to_vec(journal).map_err(|err| err.to_string())?;
    write_durably(&dir.join(JOURNAL), &text)
        .map_err(|err| format!("could not record the install: {err}"))
}

pub(crate) fn free_old_name(dir: &Path, relative: &Path, taken: &mut HashSet<PathBuf>) -> PathBuf {
    let name = relative
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    for n in 0u32.. {
        let candidate = if n == 0 {
            relative.with_file_name(format!("{name}{OLD_SUFFIX}"))
        } else {
            relative.with_file_name(format!("{name}.{n}{OLD_SUFFIX}"))
        };
        if !dir.join(&candidate).exists() && !taken.contains(&candidate) {
            taken.insert(candidate.clone());
            return candidate;
        }
    }
    relative.with_file_name(format!("{name}{OLD_SUFFIX}"))
}

pub(crate) fn plan(
    target: &Path,
    staged: &Path,
    version: &str,
    leftovers: Vec<PathBuf>,
) -> Result<Journal, String> {
    let list =
        files(staged).map_err(|err| format!("could not read the prepared version: {err}"))?;
    if list.is_empty() {
        return Err("the prepared version is empty".to_owned());
    }
    let mut taken: HashSet<PathBuf> = leftovers.iter().cloned().collect();
    let mut journal = Journal {
        version: version.to_owned(),
        leftovers,
        ..Journal::default()
    };
    for relative in list {
        let mut missing = Vec::new();
        let mut parent = relative.parent();
        while let Some(dir) = parent {
            if dir.as_os_str().is_empty()
                || target.join(dir).exists()
                || journal.created.iter().any(|created| created == dir)
            {
                break;
            }
            missing.push(dir.to_path_buf());
            parent = dir.parent();
        }
        journal.created.extend(missing.into_iter().rev());
        let to = target.join(&relative);
        if to.is_dir() {
            return Err(format!("{} is a folder", to.display()));
        }
        let old = to
            .exists()
            .then(|| free_old_name(target, &relative, &mut taken));
        journal.entries.push(Entry {
            path: relative,
            old,
        });
    }
    Ok(journal)
}

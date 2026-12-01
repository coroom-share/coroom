use super::*;

pub(crate) fn roll_forward(
    target: &Path,
    staged: &Path,
    journal: &Journal,
    rename: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    for dir in &journal.created {
        let dir = target.join(dir);
        if !dir.is_dir() {
            fs::create_dir(&dir)
                .map_err(|err| format!("could not create {}: {err}", dir.display()))?;
        }
    }
    for entry in &journal.entries {
        let from = staged.join(&entry.path);
        let to = target.join(&entry.path);
        if !from.exists() {
            if to.exists() {
                continue;
            }
            return Err(format!(
                "{} is missing from the prepared version",
                entry.path.display()
            ));
        }
        match &entry.old {
            Some(old) if to.exists() => {
                let old = target.join(old);
                if old.exists() {
                    return Err(format!("{} already exists", old.display()));
                }
                rename(&to, &old)
                    .map_err(|err| format!("could not move {} aside: {err}", to.display()))?;
            }
            None if to.exists() => {
                return Err(format!("{} appeared during the install", to.display()));
            }
            _ => {}
        }
        rename(&from, &to)
            .map_err(|err| format!("could not put {} in place: {err}", to.display()))?;
    }
    Ok(())
}

pub(crate) fn roll_back(target: &Path, staged: &Path, journal: &Journal) {
    let undo = |from: &Path, to: &Path| {
        if let Err(err) = fs::rename(from, to) {
            tracing::error!(error = %err, "could not undo a step of the update");
        }
    };
    for entry in journal.entries.iter().rev() {
        let from = staged.join(&entry.path);
        let to = target.join(&entry.path);
        if to.exists() && !from.exists() {
            if let Some(parent) = from.parent() {
                let _ = fs::create_dir_all(parent);
            }
            undo(&to, &from);
        }
        if let Some(old) = &entry.old {
            let old = target.join(old);
            if old.exists() && !to.exists() {
                undo(&old, &to);
            }
        }
    }
    for dir in journal.created.iter().rev() {
        let _ = fs::remove_dir(target.join(dir));
    }
}

pub(crate) fn committed(mut journal: Journal) -> Journal {
    journal.committed = true;
    let olds: Vec<PathBuf> = journal
        .entries
        .iter()
        .filter_map(|entry| entry.old.clone())
        .collect();
    journal.leftovers.extend(olds);
    journal.created.clear();
    journal.entries.clear();
    journal
}

pub(crate) fn restore_leftovers(dir: &Path, version: String, leftovers: Vec<PathBuf>) {
    if leftovers.is_empty() {
        let _ = fs::remove_file(dir.join(JOURNAL));
    } else {
        let _ = write_journal(
            dir,
            &Journal {
                version,
                committed: true,
                leftovers,
                ..Journal::default()
            },
        );
    }
}

pub fn swap_in(target: &Path, staged: &Path) -> Result<(), String> {
    swap_in_version(target, staged, "", &mut |from, to| fs::rename(from, to))
}

pub fn swap_in_with(
    target: &Path,
    staged: &Path,
    rename: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    swap_in_version(target, staged, "", rename)
}

pub(crate) fn swap_in_version(
    target: &Path,
    staged: &Path,
    version: &str,
    rename: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    let previous = read_journal(target)
        .filter(|journal| journal.committed)
        .map(|journal| journal.leftovers)
        .unwrap_or_default();
    let journal = plan(target, staged, version, previous.clone())?;
    write_journal(target, &journal)?;
    if let Err(err) = roll_forward(target, staged, &journal, rename) {
        roll_back(target, staged, &journal);
        restore_leftovers(target, journal.version, previous);
        return Err(err);
    }
    if let Err(err) = write_journal(target, &committed(journal)) {
        tracing::warn!(error = %err, "could not record the end of the install");
    }
    Ok(())
}

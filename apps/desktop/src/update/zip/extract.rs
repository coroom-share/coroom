use super::*;

pub fn extract(zip: &Path, dest: &Path) -> Result<(), String> {
    let file =
        fs::File::open(zip).map_err(|err| format!("could not open {}: {err}", zip.display()))?;
    let mut archive = ::zip::ZipArchive::new(file)
        .map_err(|err| format!("the new version's zip is not valid: {err}"))?;
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|err| format!("the new version's zip is not valid: {err}"))?;
        let name = entry
            .name()
            .map_err(|err| format!("the new version's zip is not valid: {err}"))?
            .into_owned();
        if entry.is_dir() || name.replace('\\', "/").ends_with('/') {
            continue;
        }
        let path =
            entry_path(&name).ok_or_else(|| format!("the zip has an invalid path: {name}"))?;
        entries.push((index, path));
    }
    let first: Option<PathBuf> = entries
        .first()
        .and_then(|(_, path)| path.components().next())
        .map(|first| PathBuf::from(first.as_os_str()));
    let strip = first.filter(|first| {
        entries
            .iter()
            .all(|(_, path)| path.starts_with(first) && path != first)
            && !entries
                .iter()
                .any(|(_, path)| path == Path::new(EXE_IN_ZIP))
    });
    let _ = fs::remove_dir_all(dest);
    fs::create_dir_all(dest)
        .map_err(|err| format!("could not create {}: {err}", dest.display()))?;
    for (index, path) in entries {
        let path = match &strip {
            Some(first) => path.strip_prefix(first).unwrap_or(&path).to_path_buf(),
            None => path,
        };
        let target = dest.join(&path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("could not create {}: {err}", parent.display()))?;
        }
        let mut entry = archive
            .by_index(index)
            .map_err(|err| format!("the new version's zip is not valid: {err}"))?;
        let mut out = fs::File::create(&target)
            .map_err(|err| format!("could not write {}: {err}", target.display()))?;
        io::copy(&mut entry, &mut out)
            .and_then(|_| out.sync_all())
            .map_err(|err| format!("could not extract {}: {err}", path.display()))?;
    }
    if !dest.join(EXE_IN_ZIP).is_file() {
        let _ = fs::remove_dir_all(dest);
        return Err(format!("the new version's zip has no {EXE_IN_ZIP}"));
    }
    Ok(())
}

pub(crate) fn files(root: &Path) -> io::Result<Vec<PathBuf>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                walk(root, &path, out)?;
            } else if let Ok(relative) = path.strip_prefix(root) {
                out.push(relative.to_path_buf());
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

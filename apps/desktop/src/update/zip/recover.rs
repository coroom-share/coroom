use super::*;
use crate::update::UpdateError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recovery {
    Nothing,
    Finished(String),
    RolledBack { version: String, err: String },
}

pub fn recover(dir: &Path) -> Recovery {
    undo_rename_probe(dir);
    let Some(journal) = read_journal(dir) else {
        return Recovery::Nothing;
    };
    if journal.committed {
        if staged_version(dir).as_deref() == Some(journal.version.as_str()) {
            discard_staged(dir);
        }
        let pending: Vec<PathBuf> = journal
            .leftovers
            .iter()
            .filter(|old| {
                let path = dir.join(old);
                path.exists() && fs::remove_file(&path).is_err()
            })
            .cloned()
            .collect();
        restore_leftovers(dir, journal.version, pending);
        return Recovery::Nothing;
    }
    let staged = dir.join(STAGING);
    let previous = journal.leftovers.clone();
    let version = journal.version.clone();
    match roll_forward(dir, &staged, &journal, &mut |from, to| fs::rename(from, to)) {
        Ok(()) => {
            if let Err(err) = write_journal(dir, &committed(journal)) {
                tracing::warn!(error = %err, "could not record the end of the install");
            }
            discard_staged(dir);
            Recovery::Finished(version)
        }
        Err(err) => {
            roll_back(dir, &staged, &journal);
            restore_leftovers(dir, version.clone(), previous);
            discard_staged(dir);
            Recovery::RolledBack { version, err }
        }
    }
}

pub fn download_and_stage(
    release: &Release,
    control: &DownloadControl,
    report: &dyn Fn(ReportKind),
) -> ReportKind {
    let failed = |err: UpdateError| ReportKind::Finished(Err(Failure::Failed(err)));
    let later = ReportKind::Finished(Err(Failure::Later));
    let Some(dir) = crate::update::exe_dir() else {
        return failed(UpdateError::Other(
            "the folder coroom is in is unknown".to_owned(),
        ));
    };
    let exe_name = crate::update::exe_name();
    {
        let Some(_install) = locks::try_exclusive(&dir.join(locks::INSTALL)) else {
            return later;
        };
        if let Err(folder) = check_writable(&dir, &exe_name) {
            return ReportKind::Finished(Err(Failure::Unwritable(folder)));
        }
        if staged_version(&dir).as_deref() == Some(release.version.as_str()) {
            return ReportKind::Finished(Ok(()));
        }
    }
    let Some(asset) = release.asset(Package::WindowsZip) else {
        return later;
    };
    let downloads = crate::update::downloads_dir();
    let agent = coroom_session::update::user_agent(crate::update::CURRENT);
    let result =
        coroom_session::update::download(asset, &downloads, &agent, control, &mut |done, total| {
            report(ReportKind::Progress(Progress::bytes(done, total)))
        });
    match result {
        Ok(Downloaded::Paused { done, total }) => ReportKind::Paused(Progress::bytes(done, total)),
        Ok(Downloaded::Done(zip)) => {
            let Some(_install) = locks::try_exclusive(&dir.join(locks::INSTALL)) else {
                return later;
            };
            match stage(&zip, &dir, &release.version, &exe_name) {
                Ok(()) => {
                    let _ = fs::remove_file(&zip);
                    ReportKind::Finished(Ok(()))
                }
                Err(err) => failed(UpdateError::Install(err)),
            }
        }
        Err(err) => failed(err),
    }
}

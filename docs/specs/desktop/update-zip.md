# coroom desktop: `update::zip`

## overview

The install of the Windows portable zip: prepare, swap the files and clean up. It is file logic
with nothing Windows-specific, so it is tested on every system with a temporary folder. Overview
of updates: [`update.md`](update.md).

| Item | Meaning |
|---|---|
| `STAGING` (`.coroom-update`) | Folder next to the executable with the new version extracted |
| `STAGED_MARKER` (`.coroom-update.version`) | The prepared version, written when extraction ends; without it `STAGING` is half done and unused |
| `JOURNAL` (`.coroom-update.journal`) | Journal of the file swap (`Journal`) |
| `PORTABLE_MARKER` (`README.txt`) | What `packaging/msix/build.ps1` leaves next to `coroom.exe`: it tells the zip's folder from, say, a local build |
| `EXE_IN_ZIP` (`coroom.exe`) | The executable in the zip; installed under the name of the one running, so a renamed executable keeps its shortcuts (and no new `coroom.exe` appears next to the old renamed one) |
| `OLD_SUFFIX` (`.old`) | Suffix of replaced files, deleted at start |
| `RENAME_PROBE` (`.coroom-probe`) | Suffix `check_writable` gives the executable for a moment |

## preparing

- `is_portable`: this executable is the zip's (a release build with `PORTABLE_MARKER` beside it).
- `check_writable(dir, exe_name)`: creating and deleting a file and renaming the executable (and
  back) work in `dir`, which is what the install does; otherwise the folder as the error. A probe
  rename left half done is fixed at the next start (`recover`, `undo_rename_probe`).
- `entry_path`: the safe relative path of a zip entry (`\` also separates: Windows PowerShell's
  `Compress-Archive` writes them so), or `None` for a directory or a path leaving the folder.
- `write_durably`: writes a file so that a cut leaves the old one or the whole new one (separate
  file, flushed, renamed over it).
- `extract(zip, dest)`: empties `dest` and extracts every file flushed to disk; when everything is
  inside one top folder (`coroom-2.1.0-windows-x64/coroom.exe`) that folder is dropped. It must
  contain `EXE_IN_ZIP`.
- `stage(zip, dir, version, exe_name)`: extracts to `dir/.coroom-update` with the executable named
  `exe_name` and records `version` as prepared once everything is on disk.
- `staged_version`, `discard_staged`, `apply_staged` (installs with `swap_in` and deletes what was
  prepared).
- `download_and_stage`: downloads the release zip, checks it and prepares it next to the
  executable. Another process installing or preparing right now, or a release that does not have
  the zip yet (uploaded after publishing), means later.

## swapping

The journal (`Journal { version, committed, created, entries, leftovers }`, each `Entry { path, old }`: where
the file goes and where the one already there is moved aside) is
written whole before anything is touched and marked done at the end with the `*.old` files left to
delete. With it a swap cut in the middle is finished (or undone) at start, and only the `*.old`
files coroom created are deleted.

- `free_old_name`: a free name to move a file aside, `x.old`, `x.1.old`, `x.2.old`… that neither
  exists nor is taken.
- `plan`: what moves from `staged` to `target`: folders to create (top down), files in order.
- `swap_in(target, staged)`: moves each existing file aside to `*.old` (Windows allows renaming a
  running executable or a DLL in use, not overwriting it) and puts the new one in place, after
  writing the journal. If anything fails it undoes everything in reverse order and the folder is as
  it was. `swap_in_with` takes the rename function (the tests make it fail midway). If the end
  cannot be recorded, the next start sees everything done and records it.
- `roll_forward`: does (or finishes) the journal's swap; each step is recognised by what is on
  disk, so it also continues a cut one. `roll_back`: undoes what was done, in reverse, from what is
  on disk. `committed`: the journal after the end. `restore_leftovers`: keeps only the earlier
  pending `*.old` files (or deletes the journal).
- `recover(dir)` at start, with the folder for this process alone: finishes or undoes a cut swap
  and deletes the journal's `*.old` files no longer in use. `Recovery::Nothing`,
  `Recovery::Finished(version)` (the files are already that version's) or
  `Recovery::RolledBack { version, err }` (the folder is as before). A cut after the end and before
  cleaning the prepared version is also handled.

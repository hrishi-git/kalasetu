use super::{git, studio::directory, Request, Result, Review, Snapshot, STALE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    pub path: String,
    pub created: u64,
    #[serde(default)]
    pub size: Option<u64>,
    hash: String,
}
fn folder(root: &Path) -> Result<PathBuf> {
    let dir = directory(root)?.join("backups");
    if dir.is_symlink() {
        return Err("Check the backup folder.".into());
    }
    Ok(dir)
}
fn hash(file: &Path) -> Result<String> {
    let mut src = fs::File::open(file).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    std::io::copy(&mut src, &mut h).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", h.finalize()))
}
fn checked(root: &Path, p: &str) -> Result<PathBuf> {
    let path = root.join(p);
    let canonical = path.canonicalize().map_err(|_| STALE)?;
    if path.is_symlink()
        || !canonical.is_file()
        || !canonical.starts_with(root.canonicalize().map_err(|_| STALE)?)
    {
        return Err("Choose a regular file inside the project.".into());
    }
    Ok(path)
}
fn inspect(root: &Path, s: &Snapshot, paths: &[String]) -> Result<Vec<Option<String>>> {
    let mut unique = std::collections::BTreeSet::new();
    let index = git(root, &["ls-files", "--stage", "-z"])?;
    let regular: std::collections::HashSet<_> = index
        .split('\0')
        .filter_map(|row| row.split_once('\t'))
        .filter(|(meta, _)| meta.starts_with("100644 ") || meta.starts_with("100755 "))
        .map(|(_, p)| p)
        .collect();
    paths
        .iter()
        .map(|p| {
            let i = s
                .files
                .binary_search_by(|f| f.path.cmp(p))
                .map_err(|_| STALE)?;
            let f = &s.files[i];
            if f.staged || !regular.contains(p.as_str()) || !unique.insert(p) {
                return Err(
                    "Only unstaged edits and deletions of tracked regular files can be undone."
                        .into(),
                );
            }
            // Never follow a replaced parent folder into another working tree.
            let mut dir = root.to_path_buf();
            for part in Path::new(p).components() {
                dir.push(part);
                if dir.is_symlink() {
                    return Err("Cannot undo edits through a link.".into());
                }
            }
            match f.status.as_str() {
                "Modified" => hash(&checked(root, p)?).map(Some),
                "Deleted" if !dir.try_exists().map_err(|_| STALE)? => Ok(None),
                _ => Err(STALE.into()),
            }
        })
        .collect()
}
pub(super) fn review(root: &Path, s: &Snapshot, req: Request) -> Result<Review> {
    if req.paths.is_empty() {
        return Err("Choose changes to undo.".into());
    }
    let hashes = inspect(root, s, &req.paths)?;
    let copies = hashes.iter().flatten().count();
    let deleted = hashes.len() - copies;
    let target = if hashes.len() == 1 {
        "this file".to_owned()
    } else {
        format!("{} files", hashes.len())
    };
    let mut detail = Vec::new();
    if copies > 0 {
        detail.push("KalaSetu will copy your edits to Backups before replacing the modified files with their last locally saved versions.".into());
    }
    if deleted > 0 {
        detail.push(format!(
            "KalaSetu will bring back {deleted} deleted {} from the last local version.",
            if deleted == 1 { "file" } else { "files" }
        ));
    }
    detail.push(
        "Only the files below will change. Your saved versions and the server stay untouched."
            .into(),
    );
    Ok(Review {
        title: format!("Undo local changes to {target}?"),
        detail: detail.join(" "),
        untracked_assets: vec![],
        items: req.paths.clone(),
        paths: req.paths.clone(),
        fingerprint: serde_json::to_string(&hashes).map_err(|e| e.to_string())?,
        request: req,
    })
}
fn backup(root: &Path, path: &str, expected: &str) -> Result<()> {
    let original = checked(root, path)?;
    let dir = folder(root)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = tempfile::Builder::new()
        .prefix("backup-")
        .tempdir_in(dir)
        .map_err(|e| e.to_string())?;
    let data = tmp.path().join("data");
    fs::copy(&original, &data).map_err(|e| e.to_string())?;
    fs::OpenOptions::new()
        .write(true)
        .open(&data)
        .and_then(|f| f.sync_all())
        .map_err(|e| e.to_string())?;
    if hash(&data)? != expected {
        return Err(STALE.into());
    }
    let record = Backup {
        id: tmp.path().file_name().unwrap().to_string_lossy().into(),
        path: path.to_owned(),
        hash: expected.to_owned(),
        size: fs::metadata(&data).ok().map(|m| m.len()),
        created: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    };
    let mut meta = fs::File::create(tmp.path().join("file.json")).map_err(|e| e.to_string())?;
    meta.write_all(&serde_json::to_vec(&record).unwrap())
        .and_then(|_| meta.sync_all())
        .map_err(|e| e.to_string())?;
    drop(meta);
    let _ = tmp.keep();
    Ok(())
}
pub(super) fn discard(root: &Path, review: &Review) -> Result<String> {
    let hashes: Vec<Option<String>> =
        serde_json::from_str(&review.fingerprint).map_err(|_| STALE)?;
    for (path, hash) in review.paths.iter().zip(&hashes) {
        if let Some(expected) = hash {
            backup(root, path, expected)?;
        }
    }
    // Revalidate the entire batch after large copies, before touching any working files.
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = temp.path().join("paths");
    fs::write(&file, review.paths.join("\0")).map_err(|e| e.to_string())?;
    let current = super::check(root, &review.request)?;
    if inspect(root, &current, &review.paths)? != hashes {
        return Err(STALE.into());
    }
    git(
        root,
        &[
            "--literal-pathspecs",
            "restore",
            "--worktree",
            &format!("--source={}", review.request.head),
            "--pathspec-file-nul",
            &format!("--pathspec-from-file={}", file.display()),
        ],
    )
    .map_err(|e| {
        format!("Check Changes and Backups. Git may have restored only some files. {e}")
    })?;
    Ok("Local changes undone. Any replaced edits are in Backups.".into())
}
pub fn list(root: &Path) -> Result<Vec<Backup>> {
    let dir = folder(root)?;
    let mut backups = Vec::new();
    if dir.exists() {
        for d in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            if d.path().is_symlink() || !d.file_name().to_string_lossy().starts_with("backup-") {
                continue;
            }
            if let Ok(bytes) = fs::read(d.path().join("file.json")) {
                if let Ok(b) = serde_json::from_slice::<Backup>(&bytes) {
                    if b.id == d.file_name().to_string_lossy() {
                        backups.push(b);
                    }
                }
            }
        }
    }
    backups.sort_by_key(|b| std::cmp::Reverse(b.created));
    Ok(backups)
}
pub fn export(root: &Path, id: &str, dest: &Path) -> Result<()> {
    let b = list(root)?
        .into_iter()
        .find(|b| b.id == id)
        .ok_or("Backup unavailable.")?;
    let src = folder(root)?.join(b.id).join("data");
    if src.is_symlink() {
        return Err("Invalid backup.".into());
    }
    let tmp =
        tempfile::NamedTempFile::new_in(dest.parent().ok_or(STALE)?).map_err(|e| e.to_string())?;
    fs::copy(src, tmp.path()).map_err(|e| e.to_string())?;
    if hash(tmp.path())? != b.hash {
        return Err("Backup verification failed.".into());
    }
    tmp.persist_noclobber(dest)
        .map_err(|_| "Choose a new filename.")?;
    Ok(())
}
fn recovery_state(root: &Path, path: &str, head: &str) -> Result<Option<String>> {
    let mut state = super::scan(root)?;
    if state.history.first().map(|v| v.id.as_str()) != Some(head) {
        return Err(STALE.into());
    }
    // Allow a clean tracked file here too. Reuse the discard checks for the index and links.
    let f = state
        .files
        .iter_mut()
        .find(|f| f.path == path)
        .ok_or(STALE)?;
    if f.status == "Unchanged" {
        f.status = "Modified".into();
    }
    Ok(inspect(root, &state, &[path.into()])?.remove(0))
}
pub fn restore_token(root: &Path, path: &str, head: &str) -> Result<String> {
    Ok(recovery_state(root, path, head)?.unwrap_or_default())
}
pub fn recover(root: &Path, path: &str, head: &str, id: &str, expected: &str) -> Result<()> {
    let source = super::super::version_path(root, path, id)?;
    if restore_token(root, path, head)? != expected {
        return Err(STALE.into());
    }
    let target = root.join(path);
    let parent = target.parent().ok_or(STALE)?;
    let dir = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let copy = dir.path().join("version");
    super::super::assets::materialize(root, id, &source, &copy)?;
    if !expected.is_empty() {
        backup(root, path, expected)?;
    }
    if restore_token(root, path, head)? != expected {
        return Err(STALE.into());
    }
    if expected.is_empty() {
        fs::hard_link(copy, target)
    } else {
        fs::rename(copy, target)
    }
    .map_err(|e| e.to_string())
}

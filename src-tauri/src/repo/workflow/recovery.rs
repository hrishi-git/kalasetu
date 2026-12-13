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
pub(super) fn review(root: &Path, s: &Snapshot, req: Request) -> Result<Review> {
    let [path] = req.paths.as_slice() else {
        return Err(STALE.into());
    };
    if !s
        .files
        .iter()
        .any(|f| &f.path == path && !f.staged && f.status == "Modified")
    {
        return Err("Only unstaged edits to a tracked file can be discarded.".into());
    }
    let fingerprint = hash(&checked(root, path)?)?;
    Ok(Review{title:"Discard this edit?".into(),detail:"KalaSetu will verify a recovery copy before restoring the last saved version. Find it under Backups on this computer.".into(),items:vec![path.clone()],paths:req.paths.clone(),request:req,fingerprint})
}
pub(super) fn discard(root: &Path, review: &Review) -> Result<String> {
    let path = &review.paths[0];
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
    if hash(&data)? != review.fingerprint {
        return Err(STALE.into());
    }
    let record = Backup {
        id: tmp.path().file_name().unwrap().to_string_lossy().into(),
        path: path.clone(),
        hash: review.fingerprint.clone(),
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
    if hash(&original)? != review.fingerprint
        || git(root, &["rev-parse", "HEAD"])?.trim() != review.request.head
        || !git(
            root,
            &[
                "--literal-pathspecs",
                "diff",
                "--cached",
                "--name-only",
                "--",
                path,
            ],
        )?
        .is_empty()
    {
        return Err(STALE.into());
    }
    git(
        root,
        &[
            "--literal-pathspecs",
            "restore",
            "--worktree",
            &format!("--source={}", review.request.head),
            "--",
            path,
        ],
    )?;
    Ok("Edit discarded. A verified copy is available in Backups.".into())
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

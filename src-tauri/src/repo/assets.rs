use super::{command, git, revision_files, Result};
use serde::Serialize;
use std::{
    io::{Read, Seek, Write},
    path::Path,
};

#[derive(Serialize, Debug, PartialEq)]
pub struct Reservation {
    pub owner: String,
    pub mine: bool,
    pub id: String,
}
pub fn parse_locks(output: &str, path: &str) -> Result<Option<Reservation>> {
    let locks: serde_json::Value =
        serde_json::from_str(output).map_err(|_| "Cannot read the server's reservation list.")?;
    for key in ["ours", "theirs"] {
        let group = locks[key]
            .as_array()
            .ok_or("This host did not verify the reservation owner.")?;
        if let Some(lock) = group
            .iter()
            .find(|item| item["path"].as_str() == Some(path))
        {
            return Ok(Some(Reservation {
                owner: lock["owner"]["name"]
                    .as_str()
                    .unwrap_or("Another artist")
                    .to_owned(),
                mine: key == "ours",
                id: lock["id"].as_str().unwrap_or_default().into(),
            }));
        }
    }
    Ok(None)
}

pub fn verified(root: &Path) -> Result<String> {
    let locks = git(
        root,
        &["lfs", "locks", "--remote=origin", "--verify", "--json"],
    )
    .map_err(|_| "Could not verify reservations. Check Git LFS, server support and sign-in.")?;
    parse_locks(&locks, "")?;
    Ok(locks)
}
pub fn release_auto(root: &Path, path: &str, id: &str) -> Result<()> {
    let Some(lock) = parse_locks(&verified(root)?, path)? else {
        return Ok(());
    };
    if !lock.mine || lock.id != id || id.is_empty() {
        return Err("Owner changed.".into());
    }
    git(
        root,
        &["lfs", "unlock", "--remote=origin", &format!("--id={id}")],
    )?;
    if parse_locks(&verified(root)?, path)?.is_some() {
        return Err("Still reserved.".into());
    }
    Ok(())
}
pub fn reserve(root: &Path, path: &str, action: &str) -> Result<Option<Reservation>> {
    let names = git(root, &["--literal-pathspecs", "ls-files", "-z", "--", path])?;
    if !names.split_terminator('\0').any(|p| p == path) {
        return Err("Save this file before reserving it.".into());
    }
    git(root, &["remote", "get-url", "origin"])
        .map_err(|_| "Reservations need a Git LFS server on origin.")?;
    let check = || {
        let locks = git(
            root,
            &["lfs", "locks", "--remote=origin", "--verify", "--json"],
        )
        .map_err(|e| {
            format!("Reservations unavailable. Check Git LFS, server support and sign-in. {e}")
        })?;
        parse_locks(&locks, path)
    };
    let current = check()?;
    match action {
        "check" => return Ok(current),
        "lock" if current.is_none() => {
            git(root, &["lfs", "lock", "--remote=origin", "--", path])?;
        }
        "unlock" if current.as_ref().is_some_and(|r| r.mine) => {
            git(root, &["lfs", "unlock", "--remote=origin", "--", path])?;
        }
        _ => return Err("Reservation changed. Check the owner again.".into()),
    }
    let updated = check()?;
    if (action == "lock" && !updated.as_ref().is_some_and(|r| r.mine))
        || (action == "unlock" && updated.is_some())
    {
        return Err("The server did not confirm the change. Check the owner again.".into());
    }
    Ok(updated)
}

fn is_pointer(file: &mut std::fs::File) -> Result<bool> {
    let mut bytes = [0; 42];
    file.rewind().map_err(|e| e.to_string())?;
    let n = file.read(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes[..n].starts_with(b"version https://git-lfs.github.com/spec/v1"))
}

// Write beside the destination, then publish atomically without replacing existing work.
pub fn restore(root: &Path, id: &str, path: &str, destination: &Path) -> Result<()> {
    if !revision_files(root, id)?.iter().any(|p| p.path == path) {
        return Err("Select a file from this version.".into());
    }
    materialize(root, id, path, destination)
}
pub(crate) fn materialize(root: &Path, id: &str, path: &str, destination: &Path) -> Result<()> {
    write_version(root, id, path, destination, None)
}
const PREVIEW_LIMIT: u64 = 64 * 1024 * 1024;
pub(crate) fn preview_version(
    root: &Path,
    id: &str,
    path: &str,
    destination: &Path,
    small: bool,
) -> Result<()> {
    let size = git(root, &["cat-file", "-s", &format!("{id}:{path}")])?;
    if size.trim().parse::<u64>().unwrap_or(u64::MAX) > PREVIEW_LIMIT {
        return Err("Preview exceeds the size limit.".into());
    }
    write_version(root, id, path, destination, Some(small))
}
fn write_version(
    root: &Path,
    id: &str,
    path: &str,
    destination: &Path,
    thumbnail: Option<bool>,
) -> Result<()> {
    if destination.exists() {
        return Err("Choose a new filename to keep the existing file.".into());
    }
    let parent = destination.parent().ok_or("Choose a destination folder.")?;
    let tmp = || tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string());
    let mut data = tmp()?;
    let out = command(root)
        .args(["cat-file", "blob", &format!("{id}:{path}")])
        .stdout(data.reopen().map_err(|e| e.to_string())?)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(
            "This version has no file contents here. For a deletion, choose an earlier version."
                .into(),
        );
    }
    if is_pointer(data.as_file_mut())? {
        if let Some(small) = thumbnail {
            // Thumbnail enumeration must never start a batch of remote transfers.
            if small {
                return Err("Select this version to load its large file.".into());
            }
            let mut header = String::new();
            data.as_file_mut().rewind().map_err(|e| e.to_string())?;
            data.as_file_mut()
                .take(1024)
                .read_to_string(&mut header)
                .map_err(|e| e.to_string())?;
            let size = header
                .lines()
                .find_map(|l| l.strip_prefix("size ")?.parse::<u64>().ok());
            if size.unwrap_or(u64::MAX) > PREVIEW_LIMIT {
                return Err("Preview exceeds the size limit.".into());
            }
        }
        let mut asset = tmp()?;
        let out = command(root)
            .env_remove("GIT_LFS_SKIP_SMUDGE")
            .args(["lfs", "smudge", "--", path])
            .stdin(data.reopen().map_err(|e| e.to_string())?)
            .stdout(asset.reopen().map_err(|e| e.to_string())?)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() || is_pointer(asset.as_file_mut())? {
            return Err("Could not download the original large file. Check Git LFS access.".into());
        }
        data = asset;
    }
    data.flush().map_err(|e| e.to_string())?;
    data.persist_noclobber(destination)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ownership() {
        let locks = r#"{"ours":[{"path":"a","owner":{"name":"A"}}],"theirs":[{"path":"b","owner":{"name":"B"}}]}"#;
        assert!(parse_locks(locks, "a").unwrap().unwrap().mine);
        assert!(!parse_locks(locks, "b").unwrap().unwrap().mine);
        assert!(parse_locks(locks, "c").unwrap().is_none());
        assert!(parse_locks("{}", "c").is_err());
    }
}

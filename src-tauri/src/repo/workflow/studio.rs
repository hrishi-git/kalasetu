use super::{git, origin, tip, Result};
use crate::repo::assets::{self, Reservation};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Default, Serialize, Deserialize)]
struct Local {
    automatic: bool,
    pending: BTreeMap<String, String>,
    owned: BTreeMap<String, Held>,
}
#[derive(Serialize, Deserialize)]
struct Held {
    id: String,
    branch: String,
    before: String,
}
#[derive(Serialize)]
pub struct Status {
    pub branch: String,
    pub head: String,
    pub incoming: Option<u64>,
    pub outgoing: Option<u64>,
    pub pending: bool,
    pub automatic: bool,
    pub held: Vec<String>,
    pub message: String,
    pub tip: String,
    pub online: bool,
}
pub(crate) fn directory(root: &Path) -> Result<PathBuf> {
    let git_dir = git(root, &["rev-parse", "--absolute-git-dir"])?;
    let path = Path::new(git_dir.trim_end()).join("kalasetu");
    if path.is_symlink() {
        return Err("Check the project metadata folder.".into());
    }
    Ok(path)
}
fn read(root: &Path) -> Result<Local> {
    let file = directory(root)?.join("studio.json");
    match fs::read(file) {
        Ok(data) => serde_json::from_slice(&data)
            .map_err(|_| "Cannot read KalaSetu's transfer record.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Local::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write(root: &Path, local: &Local) -> Result<()> {
    let dir = directory(root)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let temp = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    serde_json::to_writer(temp.as_file(), local).map_err(|e| e.to_string())?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    temp.persist(dir.join("studio.json"))
        .map_err(|e| e.to_string())?;
    Ok(())
}
fn key(root: &Path, branch: &str) -> Result<String> {
    use sha2::{Digest, Sha256};
    Ok(format!(
        "{:x}/{}",
        Sha256::digest(origin(root)?.as_bytes()),
        branch
    ))
}
pub(super) fn mark(root: &Path, branch: &str, head: &str) -> Result<()> {
    let mut state = read(root)?;
    state.pending.insert(key(root, branch)?, head.into());
    write(root, &state)
}
fn contains(root: &Path, old: &str, new: &str) -> bool {
    !new.is_empty() && (old == new || git(root, &["merge-base", "--is-ancestor", old, new]).is_ok())
}
pub(super) fn complete(root: &Path, branch: &str, remote: &str) -> Result<String> {
    let mut state = read(root)?;
    let k = key(root, branch)?;
    let mut info = Vec::new();
    if let Some(head) = state.pending.get(&k) {
        if !contains(root, head, remote) {
            return Err(
                "Last share is still unverified. Review outgoing versions before retrying.".into(),
            );
        }
        state.pending.remove(&k);
        write(root, &state)?;
        info.push("Shared and verified on the server.".to_string());
    }
    let mut released = Vec::new();
    for (path, held) in &state.owned {
        if held.branch != k || !contains(root, &held.before, remote) {
            continue;
        }
        let changed = git(
            root,
            &[
                "--literal-pathspecs",
                "diff",
                "--name-only",
                "-z",
                &held.before,
                remote,
                "--",
                path,
            ],
        )?;
        if changed.is_empty() {
            continue;
        }
        // Keep reservations for later local edits and manually reacquired locks.
        if !git(
            root,
            &[
                "--literal-pathspecs",
                "status",
                "--porcelain=v1",
                "-z",
                "--",
                path,
            ],
        )?
        .is_empty()
            || !git(
                root,
                &[
                    "--literal-pathspecs",
                    "diff",
                    "--name-only",
                    "-z",
                    remote,
                    "HEAD",
                    "--",
                    path,
                ],
            )?
            .is_empty()
        {
            continue;
        }
        match assets::release_auto(root, path, &held.id) {
            Ok(()) => released.push(path.clone()),
            Err(_) => info.push(format!(
                "Check the reservation for {path}. Release could not be verified."
            )),
        }
    }
    if !released.is_empty() {
        for path in &released {
            state.owned.remove(path);
        }
        write(root, &state)?;
        info.push(format!(
            "Released {} automatic reservations.",
            released.len()
        ));
    }
    Ok(info.join(" "))
}

pub fn status(root: &Path, fresh: bool) -> Result<Status> {
    let branch = git(root, &["symbolic-ref", "--short", "HEAD"])
        .map_err(|_| "Switch to a branch for sync status.")?
        .trim_end()
        .to_owned();
    let head = git(root, &["rev-parse", "--verify", "HEAD"])
        .unwrap_or_default()
        .trim_end()
        .to_owned();
    let local = read(root)?;
    let mut status = Status {
        branch: branch.clone(),
        head: head.clone(),
        incoming: None,
        outgoing: None,
        pending: false,
        automatic: local.automatic,
        held: vec![],
        message: String::new(),
        tip: String::new(),
        online: false,
    };
    let Ok(k) = key(root, &branch) else {
        status.message = "Local project · no matching origin configured.".into();
        return Ok(status);
    };
    status.held = local
        .owned
        .iter()
        .filter(|(_, v)| v.branch == k)
        .map(|(p, _)| p.clone())
        .collect();
    status.pending = local.pending.contains_key(&k);
    let reference = format!("refs/heads/{branch}");
    let track = format!("refs/remotes/origin/{branch}");
    let mut remote = git(root, &["rev-parse", "--verify", &track])
        .unwrap_or_default()
        .trim_end()
        .to_owned();
    if fresh {
        let check = (|| -> Result<String> {
            let id = tip(root, &reference)?;
            if !id.is_empty() && id != remote {
                git(
                    root,
                    &[
                        "fetch",
                        "--no-tags",
                        "--no-recurse-submodules",
                        "origin",
                        &format!("{reference}:{track}"),
                    ],
                )?;
                if git(root, &["rev-parse", "--verify", &track])?.trim() != id {
                    return Err("The server changed during refresh.".into());
                }
            }
            Ok(id)
        })();
        match check {
            Ok(id) => {
                remote = id;
                status.online = true;
                if status.pending || !status.held.is_empty() {
                    status.message = complete(root, &branch, &remote).unwrap_or_else(|e| e);
                    let after = read(root)?;
                    status.pending = after.pending.contains_key(&k);
                    status.held.retain(|p| after.owned.contains_key(p));
                }
            }
            Err(_) => {
                status.message =
                    "Server unavailable. Check connection and sign-in. Local saves still work."
                        .into()
            }
        }
    }
    if !remote.is_empty() && !head.is_empty() {
        let counts = git(
            root,
            &[
                "rev-list",
                "--left-right",
                "--count",
                &format!("{head}...{remote}"),
            ],
        )?;
        let mut nums = counts.split_whitespace().map(|n| n.parse().ok());
        status.outgoing = nums.next().flatten();
        status.incoming = nums.next().flatten();
    } else if remote.is_empty() && status.online {
        status.incoming = Some(0);
        status.outgoing = if head.is_empty() {
            Some(0)
        } else {
            git(root, &["rev-list", "--count", &head])?
                .trim()
                .parse()
                .ok()
        };
    }
    status.tip = remote;
    Ok(status)
}

pub fn configure(root: &Path, on: bool) -> Result<()> {
    if on {
        origin(root)?;
        assets::verified(root)?;
    }
    let mut state = read(root)?;
    state.automatic = on;
    write(root, &state)
}
fn eligible(path: &str) -> bool {
    matches!(
        path.rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "blend"
            | "psd"
            | "fbx"
            | "exr"
            | "uasset"
            | "umap"
            | "kra"
            | "tif"
            | "tiff"
            | "png"
            | "jpg"
            | "jpeg"
            | "wav"
            | "glb"
    )
}
pub fn reserve_edits(root: &Path, policy: &super::Policy) -> Result<Vec<String>> {
    let mut state = read(root)?;
    if !state.automatic {
        return Ok(vec![]);
    }
    let s = super::scan(root)?;
    let head = s
        .history
        .first()
        .ok_or("Save a version before reserving edits.")?;
    let k = key(root, &s.branch)?;
    let mut notes = vec![];
    let paths: Vec<_> = s
        .files
        .iter()
        .filter(|f| f.status == "Modified" && (eligible(&f.path) || policy.suggests(f)))
        .collect();
    if paths.is_empty() {
        return Ok(notes);
    }
    let locks = assets::verified(root)?;
    for f in paths {
        let path = &f.path;
        if let Some(Reservation { mine, owner, .. }) = assets::parse_locks(&locks, path)? {
            if !mine {
                notes.push(format!(
                    "{owner} has reserved {path}. Save a separate copy before sharing."
                ));
            }
            continue;
        }
        match assets::reserve(root, path, "lock") {
            Ok(Some(lock)) if lock.mine && !lock.id.is_empty() => {
                state.owned.insert(
                    path.clone(),
                    Held {
                        id: lock.id,
                        branch: k.clone(),
                        before: head.id.clone(),
                    },
                );
                write(root, &state)?;
                notes.push(format!("Reserved {path}"));
            }
            _ => notes.push(format!("Could not reserve {path}. Check availability.")),
        }
    }
    Ok(notes)
}
pub fn forget_lock(root: &Path, path: &str) -> Result<()> {
    let mut state = read(root)?;
    if state.owned.remove(path).is_some() {
        write(root, &state)?;
    }
    Ok(())
}

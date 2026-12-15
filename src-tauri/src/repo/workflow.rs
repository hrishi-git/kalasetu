use super::{git, run, scan, Result, Snapshot};
pub mod reconcile;
pub mod recovery;
pub mod studio;
#[cfg(test)]
pub(crate) mod tests;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Policy {
    pub extensions: Vec<String>,
    pub mib: u64,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            extensions: ["psd", "blend", "fbx", "exr", "uasset", "umap"]
                .map(String::from)
                .to_vec(),
            mib: 50,
        }
    }
}
impl Policy {
    pub fn validate(&self) -> Result<()> {
        if !(1..=4096).contains(&self.mib)
            || self.extensions.len() > 64
            || self.extensions.iter().any(|v| {
                v.is_empty()
                    || v.len() > 32
                    || !v
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            })
        {
            return Err(
                "Use up to 64 simple extensions and a threshold between 1 and 4096 MiB.".into(),
            );
        }
        Ok(())
    }
    pub fn suggests(&self, file: &super::File) -> bool {
        file.size.unwrap_or_default() >= self.mib * 1024 * 1024
            || Path::new(&file.path)
                .extension()
                .and_then(|v| v.to_str())
                .is_some_and(|v| self.extensions.iter().any(|e| e.eq_ignore_ascii_case(v)))
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Request {
    #[serde(skip)]
    pub policy: Policy,
    pub action: String,
    pub branch: String,
    pub head: String,
    pub paths: Vec<String>,
    pub message: String,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
pub struct Review {
    pub title: String,
    pub detail: String,
    pub items: Vec<String>,
    pub untracked_assets: Vec<String>,
    #[serde(skip)]
    request: Request,
    #[serde(skip)]
    fingerprint: String,
    #[serde(skip)]
    paths: Vec<String>,
}

const STALE: &str = "The project changed. Refresh and review again.";
pub(super) fn check(root: &Path, req: &Request) -> Result<Snapshot> {
    let s = scan(root)?;
    if s.branch != req.branch || s.history.first().map(|v| v.id.as_str()).unwrap_or("") != req.head
    {
        return Err(STALE.into());
    }
    if git(root, &["symbolic-ref", "HEAD"])
        .ok()
        .as_deref()
        .map(str::trim_end)
        != Some(format!("refs/heads/{}", s.branch).as_str())
    {
        return Err("Switch to a branch before continuing.".into());
    }
    let dir = git(root, &["rev-parse", "--absolute-git-dir"])?;
    if [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-apply",
        "rebase-merge",
        "sequencer",
        "index.lock",
        "BISECT_START",
    ]
    .iter()
    .any(|p| Path::new(dir.trim_end()).join(p).exists())
        || s.files.iter().any(|f| f.status == "Conflict")
    {
        return Err("Finish the active Git operation or resolve conflicts first.".into());
    }
    Ok(s)
}

fn add(root: &Path, paths: &[String], index: Option<&Path>, large: bool) -> Result<String> {
    // A NUL-delimited file avoids Windows command length limits and wildcards.
    if !paths.is_empty() {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let file = temp.path().join("paths");
        std::fs::write(&file, paths.join("\0")).map_err(|e| e.to_string())?;
        let path_arg = format!("--pathspec-from-file={}", file.display());
        let mut args = Vec::new();
        if large {
            args.extend([
                "-c",
                "filter.lfs.process=git-lfs filter-process",
                "-c",
                "filter.lfs.required=true",
            ]);
        }
        args.extend([
            "--literal-pathspecs",
            "add",
            "-A",
            "--pathspec-file-nul",
            &path_arg,
        ]);
        run(root, &args, index)?;
    }
    Ok(run(root, &["write-tree"], index)?.trim().into())
}

fn draft(root: &Path, s: &Snapshot, req: &Request) -> Result<Review> {
    if req.message.trim().is_empty() || req.paths.is_empty() {
        return Err("Choose files and describe the change first.".into());
    }
    let mut paths = BTreeSet::new();
    let mut items = Vec::new();
    if s.files
        .iter()
        .any(|f| f.path == ".gitattributes" && f.status != "Unchanged")
        && !req.paths.iter().any(|p| p == ".gitattributes")
    {
        return Err("Include .gitattributes so your teammates receive the same file rules.".into());
    }
    let selected: BTreeSet<_> = req.paths.iter().collect();
    if s.files
        .iter()
        .any(|f| f.staged && !selected.contains(&f.path))
    {
        return Err("Other files are staged. Finish those changes in Git first, or include them explicitly.".into());
    }
    let status = git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "-uall",
            "--ignore-submodules=none",
        ],
    )?;
    // A partially staged file has two different revisions. Never replace either silently.
    let mut rows = status.split_terminator('\0');
    let mut already_staged = BTreeSet::new();
    while let Some(row) = rows.next() {
        let code = row.get(..2).ok_or(STALE)?;
        if !code.starts_with(['?', ' ']) {
            if !code.ends_with(' ') {
                return Err(
                    "A file has both staged and unstaged changes. Finish staging in Git first."
                        .into(),
                );
            }
            already_staged.insert(row.get(3..).ok_or(STALE)?);
        }
        if code.contains(['R', 'C']) {
            already_staged.insert(rows.next().ok_or(STALE)?);
        }
    }
    for path in &req.paths {
        // scan returns lexically sorted paths, including rows beyond the UI page.
        let f = &s.files[s
            .files
            .binary_search_by(|f| f.path.cmp(path))
            .map_err(|_| STALE)?];
        if f.status == "Unchanged" {
            return Err(STALE.into());
        }
        if root.join(path).is_dir() {
            return Err("Save nested projects separately.".into());
        }
        paths.insert(path.clone());
        items.push(format!("{} · {}", f.status, path));
        if let Some(old) = &f.from {
            if root.join(old).exists() && !old.eq_ignore_ascii_case(path) {
                return Err("The original path still exists. Review the rename in Git.".into());
            }
            paths.insert(old.clone());
            items.push(format!("Previous name · {old}"));
        }
    }
    let paths: Vec<_> = paths.into_iter().collect();
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let index = temp.path().join("index");
    if !req.head.is_empty() {
        run(root, &["read-tree", &req.head], Some(&index))?;
    }
    let tracked = super::large_file_paths(root, &paths)?;
    let mut detail = format!("{} · {}", s.branch, req.message.trim());
    if !tracked.is_empty() {
        git(root,&["lfs","version"]).map_err(|_|"This project needs the large file component. Install Git LFS with Git for Windows and retry.")?;
        detail.push_str(" · Large file storage will be used automatically.");
    }

    let untracked_assets = s
        .files
        .iter()
        .filter(|f| {
            f.status != "Deleted"
                && paths.binary_search(&f.path).is_ok()
                && !tracked.contains(&f.path)
                && req.policy.suggests(f)
        })
        .map(|f| f.path.clone())
        .collect();
    let fingerprint = add(root, &paths, Some(&index), !tracked.is_empty())?;
    let changed = run(
        root,
        &["diff", "--cached", "--no-renames", "--name-only", "-z"],
        Some(&index),
    )?;
    if changed.is_empty()
        || changed
            .split_terminator('\0')
            .any(|p| paths.binary_search_by(|x| x.as_str().cmp(p)).is_err())
    {
        return Err(STALE.into());
    }
    let paths = paths
        .into_iter()
        .filter(|p| !already_staged.contains(p.as_str()))
        .collect();
    Ok(Review {
        title: "Save on this computer?".into(),
        detail,
        untracked_assets,
        items,
        request: req.clone(),
        paths,
        fingerprint,
    })
}

pub(super) fn origin(root: &Path) -> Result<String> {
    let url = git(root, &["remote", "get-url", "origin"])
        .map_err(|_| "This project needs an origin remote. Add one in Git first.")?;
    let push = git(root, &["remote", "get-url", "--push", "--all", "origin"])?;
    if url != push
        || url.lines().count() != 1
        || url.contains(['?', '#'])
        || url.split_once("://").is_some_and(|(scheme, rest)| {
            let authority = rest.split('/').next().unwrap_or("");
            authority
                .split_once('@')
                .is_some_and(|(user, _)| scheme != "ssh" || user.contains(':'))
        })
    {
        return Err(
            "Use one origin with a matching push address and no embedded credentials.".into(),
        );
    }
    Ok(url.trim_end().into())
}

fn tip(root: &Path, reference: &str) -> Result<String> {
    let output = git(root, &["ls-remote", "--refs", "origin", reference])?;
    Ok(output
        .lines()
        .find_map(|l| {
            l.split_once('\t')
                .filter(|(_, name)| *name == reference)
                .map(|(id, _)| id.to_owned())
        })
        .unwrap_or_default())
}

pub fn prepare(root: &Path, req: Request) -> Result<Review> {
    if req.action == "share" {
        crate::managed::check(root, true)?;
    }
    req.policy.validate()?;
    let s = check(root, &req)?;
    if req.action == "save" {
        return draft(root, &s, &req);
    }
    if req.action == "discard" {
        return recovery::review(root, &s, req);
    }
    if req.action == "lfs" {
        if s.files
            .iter()
            .any(|f| f.path == ".gitattributes" && f.status != "Unchanged")
        {
            return Err("Save your .gitattributes changes before enabling large files.".into());
        }
        git(root, &["lfs", "version"]).map_err(|_| "Install Git LFS first.")?;
        if root.join(".gitattributes").is_symlink() {
            return Err("Check the .gitattributes link in Git before proceeding.".into());
        }
        let items = if req.paths.is_empty() {
            if req.policy.extensions.is_empty() {
                return Err("Add file types in Workspace settings first.".into());
            }
            req.policy
                .extensions
                .iter()
                .map(|ext| format!("*.{ext}"))
                .collect::<Vec<String>>()
        } else {
            let mut rules = BTreeSet::new();
            for path in &req.paths {
                if s.files.binary_search_by(|f| f.path.cmp(path)).is_err() {
                    return Err(STALE.into());
                }
                let ext=Path::new(path).extension().and_then(|v|v.to_str()).filter(|v|!v.is_empty() && v.len()<=32 && v.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'_' || b==b'-')).ok_or("This filename needs a custom tracking rule. Configure it in Git before saving.")?;
                rules.insert(format!("*.{ext}"));
            }
            rules.into_iter().collect()
        };
        return Ok(Review{
            title:"Enable large file storage (Git LFS)?".into(),
            detail:"Sets up this computer for the file types below and adds shared rules to .gitattributes. Save that file to share the rules. Existing history stays unchanged.".into(),
            items,untracked_assets:vec![],paths:vec![],
            fingerprint:git(root,&["ls-files","-s","--",".gitattributes"])?,
            request:req
        });
    }
    if !matches!(req.action.as_str(), "share" | "update") {
        return Err("Unknown operation".into());
    }
    let share = req.action == "share";
    if !share && s.files.iter().any(|f| f.status != "Unchanged") {
        return Err("Save or move your local changes before getting updates.".into());
    }
    if req.head.is_empty() {
        return Err("Save a first version before syncing.".into());
    }
    let url = origin(root)?;
    let reference = format!("refs/heads/{}", s.branch);
    let remote = tip(root, &reference)?;
    if remote == req.head {
        return Err("Already up to date.".into());
    }
    if remote.is_empty() && !share {
        return Err("This branch has not been shared yet.".into());
    }
    if !remote.is_empty() {
        git(
            root,
            &[
                "fetch",
                "--progress",
                "--no-tags",
                "--no-recurse-submodules",
                "origin",
                &reference,
            ],
        )?;
        if git(root, &["rev-parse", "--verify", "FETCH_HEAD"])?.trim() != remote {
            return Err("The server changed during the check. Review updates again.".into());
        }
        let (old, new) = if share {
            (&remote, &req.head)
        } else {
            (&req.head, &remote)
        };
        if git(root, &["merge-base", "--is-ancestor", old, new]).is_err() {
            if git(root, &["merge-base", "--is-ancestor", new, old]).is_err() {
                return Err("You and the team both saved changes. Check for updates, then choose Compare versions.".into());
            }
            return Err(if share {
                "The team has newer versions. Pull updates before uploading."
            } else {
                "Your saved versions are ahead. Upload them when you’re ready."
            }
            .into());
        }
    }
    let range = if remote.is_empty() {
        req.head.clone()
    } else if share {
        format!("{}..{}", remote, req.head)
    } else {
        format!("{}..{}", req.head, remote)
    };
    let items = git(
        root,
        &[
            "log",
            "--no-show-signature",
            "--format=%h · %s",
            &range,
            "--",
        ],
    )?
    .lines()
    .map(String::from)
    .collect();
    Ok(Review {
        title: if share {
            "Upload these versions?"
        } else {
            "Get these updates?"
        }
        .into(),
        detail: format!(
            "{} · {}{}",
            url,
            s.branch,
            if remote.is_empty() {
                " · New remote branch"
            } else if share {
                " · All team versions are included locally"
            } else {
                ""
            }
        ),
        items,
        request: req,
        untracked_assets: vec![],
        fingerprint: remote,
        paths: vec![],
    })
}

pub fn confirm(root: &Path, review: Review) -> Result<String> {
    let req = &review.request;
    if prepare(root, req.clone())? != review {
        return Err(STALE.into());
    }
    match req.action.as_str() {
        "discard" => recovery::discard(root, &review),
        "save" => {
            git(root, &["var", "GIT_AUTHOR_IDENT"])
                .map_err(|_| "Set your Git name and email before saving.")?;
            if add(
                root,
                &review.paths,
                None,
                !super::large_file_paths(root, &review.paths)?.is_empty(),
            )? != review.fingerprint
            {
                return Err(
                    "The files changed during staging. Review the staged changes before retrying."
                        .into(),
                );
            }
            git(root, &["commit", "-m", req.message.trim()])
                .map_err(|e| format!("Check the staged files before retrying. {e}"))?;
            if git(root, &["rev-parse", "HEAD^{tree}"])?.trim() != review.fingerprint {
                return Err(
                    "The saved version differs from the review. Check History before sharing."
                        .into(),
                );
            }
            Ok("Version saved on this computer.".into())
        }
        "share" => {
            crate::managed::check(root, true)?;
            let reference = format!("refs/heads/{}", req.branch);
            let target = format!("{}:{}", req.head, reference);
            studio::mark(root, &req.branch, &req.head)?;
            git(
                root,
                &[
                    "-c",
                    "push.followTags=false",
                    "push",
                    "--progress",
                    "--no-force",
                    "--recurse-submodules=no",
                    "origin",
                    &target,
                ],
            ).map_err(|e|format!("Upload unverified. Your local version is saved. Check for updates before retrying. {e}"))?;
            if tip(root, &reference).ok().as_deref() != Some(req.head.as_str()) {
                return Err("Upload finished but the remote version could not be verified. Check before retrying.".into());
            }
            Ok(studio::complete(root, &req.branch, &req.head)
                .unwrap_or_else(|e| format!("Upload verified. Check reservations. {e}")))
        }
        "update" => {
            git(
                root,
                &[
                    "merge",
                    "--ff-only",
                    "--no-autostash",
                    "--no-overwrite-ignore",
                    &review.fingerprint,
                ],
            )?;
            Ok("Project updated.".into())
        }
        "lfs" => {
            git(root, &["lfs", "install", "--local"])?;
            let mut args = vec!["lfs", "track"];
            args.extend(review.items.iter().map(String::as_str));
            git(root, &args)?;
            Ok("Large files enabled. Review and save .gitattributes.".into())
        }
        _ => Err(STALE.into()),
    }
}

pub fn validate_url(url: &str) -> Result<()> {
    let valid = ["https://", "ssh://", "git@"].iter().any(|prefix| {
        url.strip_prefix(prefix).is_some_and(|tail| {
            !tail.starts_with(['-', '/'])
                && tail.contains('/')
                && tail
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .split_once('@')
                    .is_none_or(|(user, _)| prefix == &"ssh://" && !user.contains(':'))
                && (prefix != &"git@"
                    || tail.split_once(':').is_some_and(|(host, path)| {
                        !host.contains('/') && !host.is_empty() && !path.is_empty()
                    }))
        })
    });
    if !valid
        || url.contains(['?', '#', '\\'])
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(
            "Enter a trusted HTTPS or SSH clone address without embedded passwords or tokens."
                .into(),
        );
    }
    Ok(())
}

pub fn clone_project(
    folder: &Path,
    url: &str,
    account: Option<&super::accounts::Account>,
) -> Result<Snapshot> {
    validate_url(url)?;
    if folder
        .read_dir()
        .map_err(|e| e.to_string())?
        .next()
        .is_some()
    {
        return Err("Choose a new empty folder for this project.".into());
    }
    let config = account
        .map(|a| super::accounts::clone_identity(a, url))
        .transpose()?;
    let mut args = vec!["-c", "protocol.file.allow=never", "clone", "--progress"];
    if let Some(setting) = config.as_deref() {
        args.extend(["--config", setting]);
    }
    args.extend(["--", url, "."]);
    git(folder, &args)?;
    scan(folder)
}

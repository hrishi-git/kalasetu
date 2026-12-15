use super::{check, git, origin, run, tip, Request, Result, STALE};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};

// Keep the working index untouched until the artist has reviewed the entire merge.
#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct Plan {
    pub head: String,
    pub remote: String,
    pub branch: String,
    pub conflicts: Vec<String>,
    pub incoming: Vec<String>,
    #[serde(skip)]
    destination: String,
}
fn index(root: &Path, head: &str, remote: &str, file: &Path) -> Result<Vec<String>> {
    let base = git(root, &["merge-base", "--all", head, remote])?;
    if base.lines().count() != 1 || [head, remote].contains(&base.trim()) {
        return Err("No simple divergence to resolve. Check for updates again.".into());
    }
    for side in [head, remote] {
        let renames = git(
            root,
            &[
                "diff",
                "--find-renames",
                "--diff-filter=R",
                "--name-only",
                "-z",
                base.trim(),
                side,
                "--",
            ],
        )?;
        if !renames.is_empty() {
            return Err("This merge includes renamed files. Review it in Git.".into());
        }
    }
    run(
        root,
        &["read-tree", "-i", "-m", base.trim(), head, remote],
        Some(file),
    )?;
    let mut stages = BTreeMap::<String, u8>::new();
    let raw = run(root, &["ls-files", "-u", "-z"], Some(file))?;
    for row in raw.split_terminator('\0') {
        let (meta, path) = row.split_once('\t').ok_or(STALE)?;
        if !meta.starts_with("100644 ") {
            return Err("Special file conflicts need review in Git.".into());
        }
        let stage = meta.split_whitespace().last().ok_or(STALE)?;
        *stages.entry(path.into()).or_default() |= match stage {
            "1" => 1,
            "2" => 2,
            "3" => 4,
            _ => return Err(STALE.into()),
        };
    }
    if stages.values().any(|v| !matches!(v, 6 | 7)) {
        return Err(
            "A deletion conflicts with an edit. Preserve both versions and review in Git.".into(),
        );
    }
    Ok(stages.into_keys().collect())
}

pub fn plan(root: &Path, branch: String, head: String) -> Result<Plan> {
    let req = Request {
        policy: Default::default(),
        branch: branch.clone(),
        head: head.clone(),
        message: String::new(),
        paths: vec![],
        action: "merge".into(),
    };
    let s = check(root, &req)?;
    if s.files.iter().any(|f| f.status != "Unchanged") {
        return Err("Save or move all edits before combining versions.".into());
    }
    let destination = origin(root)?;
    let reference = format!("refs/heads/{branch}");
    let remote = tip(root, &reference)?;
    if remote.is_empty() {
        return Err("No remote branch.".into());
    }
    git(
        root,
        &[
            "fetch",
            "--no-tags",
            "--no-recurse-submodules",
            "origin",
            &reference,
        ],
    )?;
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let conflicts = index(root, &head, &remote, &temp.path().join("index"))?;
    let incoming = git(
        root,
        &[
            "log",
            "--no-show-signature",
            "--format=%h · %s",
            &format!("{head}..{remote}"),
            "--",
        ],
    )?
    .lines()
    .map(String::from)
    .collect();
    Ok(Plan {
        head,
        remote,
        branch,
        conflicts,
        incoming,
        destination,
    })
}
pub fn combine(root: &Path, p: Plan, choices: BTreeMap<String, String>) -> Result<String> {
    if p != plan(root, p.branch.clone(), p.head.clone())? {
        return Err(STALE.into());
    }
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = temp.path().join("index");
    if index(root, &p.head, &p.remote, &file)? != p.conflicts || p.conflicts.len() != choices.len()
    {
        return Err(STALE.into());
    }
    for path in &p.conflicts {
        let side = match choices.get(path).map(String::as_str) {
            Some("mine") => &p.head,
            Some("team") => &p.remote,
            _ => return Err("Choose a version for every conflict.".into()),
        };
        let blob = git(root, &["rev-parse", "--verify", &format!("{side}:{path}")])?;
        run(
            root,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                "100644",
                blob.trim(),
                path,
            ],
            Some(&file),
        )?;
    }
    let tree = run(root, &["write-tree"], Some(&file))?;
    let commit = git(
        root,
        &[
            "commit-tree",
            tree.trim(),
            "-p",
            &p.head,
            "-p",
            &p.remote,
            "-m",
            "Combine local and team versions in KalaSetu",
        ],
    )?;
    if git(root, &["rev-parse", "HEAD"])?.trim() != p.head
        || git(root, &["symbolic-ref", "HEAD"])?.trim() != format!("refs/heads/{}", p.branch)
        || !git(root, &["status", "--porcelain=v1", "-z", "-uall"])?.is_empty()
    {
        return Err(STALE.into());
    }
    git(
        root,
        &[
            "merge",
            "--ff-only",
            "--no-overwrite-ignore",
            "--no-autostash",
            commit.trim(),
        ],
    )?;
    Ok("Combined locally. Both versions remain in History. Review Share when ready.".into())
}

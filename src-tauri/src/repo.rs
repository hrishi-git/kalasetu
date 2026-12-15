use serde::Serialize;
pub mod accounts;
pub mod assets;
pub mod workflow;
use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

pub type Result<T> = std::result::Result<T, String>;
pub fn studio_remote(root: &Path) -> Result<String> {
    let url = workflow::origin(root)?;
    let u = reqwest::Url::parse(&url).map_err(|_| "Studio needs an HTTPS Gitea project.")?;
    if u.scheme() != "https"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.path().trim_start_matches('/').split('/').count() != 2
    {
        return Err("Connect an HTTPS project with no embedded account.".into());
    }
    Ok(url)
}
pub fn studio_changes(root: &Path) -> Result<usize> {
    Ok(git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "-uall",
            "--ignore-submodules=none",
        ],
    )?
    .split_terminator('\0')
    .filter(|s| !s.is_empty())
    .count())
}
pub fn cleanup_ready(root: &Path, remote: &str) -> Result<()> {
    if studio_remote(root)? != remote
        || !root.join(".git").is_dir()
        || root.join(".git").is_symlink()
        || root.join(".gitmodules").exists()
        || [
            "MERGE_HEAD",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-merge",
            "rebase-apply",
            "index.lock",
        ]
        .iter()
        .any(|p| root.join(".git").join(p).exists())
        || git(root, &["ls-files", "-v", "-z"])?
            .split_terminator('\0')
            .any(|entry| !entry.starts_with("H "))
        || git(root, &["worktree", "list", "--porcelain", "-z"])?
            .split_terminator('\0')
            .filter(|s| s.starts_with("worktree "))
            .count()
            != 1
    {
        return Err(
            "Use a single standalone checkout with its original server and no submodules.".into(),
        );
    }
    if !git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--ignored",
            "-uall",
            "--ignore-submodules=none",
        ],
    )?
    .is_empty()
    {
        return Err(
            "Local, ignored or untracked files remain. Review and preserve them first.".into(),
        );
    }
    git(root, &["rev-parse", "--verify", "HEAD"])?;
    if !git(
        root,
        &[
            "rev-list",
            "--max-count=1",
            "HEAD",
            "--all",
            "--not",
            "--remotes=origin",
        ],
    )?
    .trim()
    .is_empty()
        || !git(root, &["stash", "list", "--format=%H"])?.is_empty()
    {
        return Err("Local versions or stashes remain. Preserve them before cleanup.".into());
    }
    Ok(())
}
#[test]
fn cleanup_guards() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let remote = "https://example.org/team/project.git";
    git(root, &["init", "-b", "main"]).unwrap();
    git(root, &["remote", "add", "origin", remote]).unwrap();
    std::fs::write(root.join(".gitignore"), "cache\n").unwrap();
    git(root, &["add", "."]).unwrap();
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            "test",
        ],
    )
    .unwrap();
    assert!(cleanup_ready(root, remote).is_err());
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"]).unwrap();
    cleanup_ready(root, remote).unwrap();
    assert!(cleanup_ready(root, "https://example.org/team/other").is_err());
    std::fs::write(root.join("cache"), "ignored").unwrap();
    assert!(cleanup_ready(root, remote).is_err());
    std::fs::write(root.join("art"), "untracked").unwrap();
    assert_eq!(studio_changes(root).unwrap(), 1);
}

#[derive(Serialize, Debug, Clone, PartialEq, Hash)]
pub struct File {
    pub path: String,
    pub status: String,
    pub staged: bool,
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    modified: Option<u64>,
    size: Option<u64>,
}

#[derive(Serialize, Debug, Hash)]
pub struct Revision {
    pub id: String,
    pub author: String,
    pub date: String,
    pub title: String,
}

#[derive(Serialize, Debug)]
pub struct Snapshot {
    pub fingerprint: String,
    pub root: String,
    pub name: String,
    pub branch: String,
    pub files: Vec<File>,
    pub history: Vec<Revision>,
}

// Feed paths as data, including names containing newlines or leading dashes.
fn large_file_paths(root: &Path, paths: &[String]) -> Result<std::collections::BTreeSet<String>> {
    use std::io::{Seek, Write};
    let mut input = tempfile::tempfile().map_err(|e| e.to_string())?;
    for p in paths {
        input
            .write_all(p.as_bytes())
            .and_then(|_| input.write_all(&[0]))
            .map_err(|e| e.to_string())?;
    }
    input.rewind().map_err(|e| e.to_string())?;
    let out = command(root)
        .args(["check-attr", "-z", "--stdin", "filter"])
        .stdin(input)
        .output()
        .map_err(|e| e.to_string())?;
    let failed = "Could not check large file rules.";
    if !out.status.success() {
        return Err(failed.into());
    }
    let rows = String::from_utf8(out.stdout).map_err(|_| failed)?;
    let values: Vec<_> = rows.split_terminator('\0').collect();
    if values.len() != paths.len() * 3 {
        return Err(failed.into());
    }
    Ok(values
        .chunks_exact(3)
        .filter(|r| r[2] == "lfs")
        .map(|r| r[0].into())
        .collect())
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    run(dir, args, None)
}

fn command(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
    ] {
        cmd.env_remove(var);
    }
    cmd.current_dir(dir)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .args([
            "--no-optional-locks",
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "color.ui=false",
        ]);
    cmd
}

thread_local! {
    static PROGRESS: std::cell::RefCell<Option<tauri::ipc::Channel<String>>> = const { std::cell::RefCell::new(None) };
}

pub fn reporting<T>(
    channel: tauri::ipc::Channel<String>,
    f: impl FnOnce() -> Result<T>,
) -> Result<T> {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            PROGRESS.with(|p| p.take());
        }
    }
    let _clear = Clear;
    PROGRESS.with(|p| p.replace(Some(channel)));
    f()
}

fn transfer(
    cmd: &mut Command,
    channel: tauri::ipc::Channel<String>,
) -> std::io::Result<std::process::Output> {
    use std::io::{BufRead, BufReader};
    let mut child = cmd
        .env("GIT_PROGRESS_DELAY", "0")
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let stream = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut errors = Vec::new();
        for chunk in BufReader::new(stream)
            .split(b'\r')
            .map_while(std::result::Result::ok)
        {
            for line in chunk.split(|b| *b == b'\n') {
                let line = String::from_utf8_lossy(line);
                if line.contains('%') {
                    let _ = channel.send(line.trim().to_owned());
                } else if !line.is_empty() {
                    errors.extend_from_slice(line.as_bytes());
                    errors.push(b'\n');
                }
            }
        }
        errors
    });
    let mut out = child.wait_with_output()?;
    out.stderr = reader.join().unwrap_or_default();
    Ok(out)
}

fn run(dir: &Path, args: &[&str], index: Option<&Path>) -> Result<String> {
    let mut cmd = command(dir);
    if let Some(path) = index {
        cmd.env("GIT_INDEX_FILE", path);
    }
    cmd.args(args);
    let channel = PROGRESS.with(|p| p.borrow().clone());
    let out = match channel {
        Some(c) if args.contains(&"--progress") => transfer(&mut cmd, c),
        _ => cmd.output(),
    }
    .map_err(|_| {
        "Cannot run Git. Check that Git is installed and the project folder is available."
    })?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        return Err(if msg.contains("not a git repository") {
            "This folder isn't a Git project. Choose a folder containing a working copy.".into()
        } else {
            msg.trim().to_owned()
        });
    }
    String::from_utf8(out.stdout).map_err(|_| {
        "This project contains a filename or Git record that isn't valid UTF-8.".into()
    })
}

fn files(tracked: &str, changes: &str) -> Result<Vec<File>> {
    let mut list = BTreeMap::new();
    for path in tracked.split_terminator('\0') {
        list.insert(
            path,
            File {
                path: path.into(),
                status: "Unchanged".into(),
                modified: None,
                size: None,
                staged: false,
                from: None,
            },
        );
    }
    // In porcelain v1 -z rename records the destination comes first.
    let mut records = changes.split_terminator('\0');
    while let Some(row) = records.next() {
        let code = row.get(..2).ok_or("Incomplete Git status")?;
        let path = row.get(3..).ok_or("Missing file path")?;
        let mut from = None;
        if code.contains(['R', 'C']) {
            let old = records.next().ok_or("Missing original path")?;
            if code.contains('R') {
                list.remove(old);
            }
            from = Some(old.into());
        }
        let status = match code {
            "??" => "New",
            "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU" => "Conflict",
            _ if code.contains('D') => "Deleted",
            _ if code.contains('R') => "Renamed",
            _ if code.contains('A') || code.contains('C') => "Added",
            _ => "Modified",
        };
        list.insert(
            path,
            File {
                path: path.into(),
                status: status.into(),
                modified: None,
                size: None,
                staged: status != "Conflict" && !code.starts_with([' ', '?']),
                from,
            },
        );
    }
    Ok(list.into_values().collect())
}

pub fn scan(folder: &Path) -> Result<Snapshot> {
    let top = git(folder, &["rev-parse", "--show-toplevel"])?;
    let root = Path::new(top.trim_end_matches(['\r', '\n']));
    crate::managed::check(root, false)?;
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
    let tracked = git(root, &["ls-files", "--cached", "-z"])?;
    let branch = git(root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .or_else(|_| git(root, &["symbolic-ref", "--short", "HEAD"]))?;
    let mut history = Vec::new();
    if git(root, &["rev-parse", "--verify", "HEAD"]).is_ok() {
        let log = git(
            root,
            &[
                "log",
                "-80",
                "--no-show-signature",
                "-z",
                "--format=%H%x00%an%x00%aI%x00%s",
            ],
        )?;
        let mut fields = log.split_terminator('\0');
        while let Some(id) = fields.next() {
            history.push(Revision {
                id: id.into(),
                author: fields.next().ok_or("Missing author")?.into(),
                date: fields.next().ok_or("Missing date")?.into(),
                title: fields.next().ok_or("Missing title")?.into(),
            });
        }
    }
    let mut files = files(&tracked, &status)?;
    let fill = |chunk: &mut [File]| {
        for file in chunk {
            if file.status == "Deleted" {
                continue;
            }
            if let Ok(meta) = root.join(&file.path).symlink_metadata() {
                if meta.is_file() {
                    file.size = Some(meta.len());
                    file.modified = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|t| t.as_micros() as u64);
                }
            }
        }
    };
    if files.len() < 2048 {
        fill(&mut files);
    } else {
        std::thread::scope(|scope| {
            let width = files.len().div_ceil(4);
            for chunk in files.chunks_mut(width) {
                scope.spawn(move || fill(chunk));
            }
        });
    }
    // Only a hint for background display refreshes. Writes always recheck Git.
    use std::hash::{Hash, Hasher};
    let mut digest = std::collections::hash_map::DefaultHasher::new();
    (&root, &branch, &files, &history).hash(&mut digest);
    Ok(Snapshot {
        fingerprint: format!("{:016x}", digest.finish()),
        root: root.to_string_lossy().into(),
        name: root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        branch: if branch.trim() == "HEAD" {
            "Detached HEAD".into()
        } else {
            branch.trim().into()
        },
        files,
        history,
    })
}

pub fn revision_files(root: &Path, id: &str) -> Result<Vec<File>> {
    if !matches!(id.len(), 40 | 64) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid version".into());
    }
    let raw = git(
        root,
        &[
            "diff-tree",
            "--root",
            "--diff-merges=first-parent",
            "--no-commit-id",
            "--no-renames",
            "-r",
            "--raw",
            "--no-abbrev",
            "-z",
            id,
            "--",
        ],
    )?;
    let mut fields = raw.split_terminator('\0');
    let mut rows = Vec::new();
    let mut objects = Vec::new();
    while let Some(record) = fields.next() {
        let mut parts = record.split_whitespace().rev();
        let code = parts.next().ok_or("Missing change type")?;
        let object = parts.next().ok_or("Missing file revision")?;
        if code != "D" {
            objects.push(object);
        }
        let path = fields.next().ok_or("Incomplete version record")?;
        let status = match code {
            "A" => "Added",
            "D" => "Deleted",
            _ => "Modified",
        };
        rows.push(File {
            path: path.into(),
            status: status.into(),
            modified: None,
            size: None,
            staged: false,
            from: None,
        });
    }
    // Query only changed blobs. Walking the whole tree for each history click
    // makes a single asset change expensive in a large studio repository.
    if !objects.is_empty() {
        use std::io::{Seek, Write};
        let mut input = tempfile::tempfile().map_err(|e| e.to_string())?;
        writeln!(input, "{}", objects.join("\n"))
            .and_then(|_| input.rewind())
            .map_err(|e| e.to_string())?;
        let result = command(root)
            .arg("cat-file")
            .arg("--batch-check=%(objectsize)")
            .stdin(input)
            .output()
            .map_err(|e| e.to_string())?;
        if result.status.success() {
            let sizes = String::from_utf8_lossy(&result.stdout);
            for (f, n) in rows
                .iter_mut()
                .filter(|f| f.status != "Deleted")
                .zip(sizes.lines())
            {
                f.size = n.parse().ok();
            }
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn reject_incomplete_records_and_invalid_revision() {
        assert!(files("", "R  new\0").is_err());
        assert!(revision_files(Path::new("."), "--all").is_err());
    }

    #[test]
    fn staged_and_unstaged_edits() {
        let rows = files("a\0b\0c\0", "MM a\0 M b\0AA c\0").unwrap();
        assert!(rows[0].staged);
        assert!(!rows[1].staged);
        assert!(!rows[2].staged);
        assert_eq!(rows[2].status, "Conflict");
    }

    #[test]
    fn status_records() {
        let rows = files("old\0keep\0", "R  new name\0old\0UU conflict\0?? कला.png\0").unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].status, "Conflict");
        assert_eq!(rows[2].from.as_deref(), Some("old"));
        assert!(rows[2].staged);
        assert_eq!(rows[3].status, "New");
    }

    #[test]
    fn refresh_large_worktree() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        git(root, &["init", "-b", "main"]).unwrap();
        for i in 0..2050 {
            fs::write(root.join(format!("frame{i}.txt")), "abc").unwrap();
        }
        let first = scan(root).unwrap();
        assert_eq!(first.files.len(), 2050);
        assert!(first.files.iter().all(|f| f.size == Some(3)));
        assert_eq!(first.fingerprint, scan(root).unwrap().fingerprint);
        fs::write(root.join("frame1024.txt"), "edited").unwrap();
        assert_ne!(first.fingerprint, scan(root).unwrap().fingerprint);
    }

    #[test]
    fn real_worktree() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert!(scan(root).is_err());
        git(root, &["init", "-b", "main"]).unwrap();
        assert!(scan(root).unwrap().history.is_empty());
        fs::create_dir(root.join("art")).unwrap();
        fs::write(root.join("art/कला file.txt"), "abc").unwrap();
        fs::write(root.join("old"), "delete me").unwrap();
        git(root, &["add", "."]).unwrap();
        git(
            root,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "First version",
            ],
        )
        .unwrap();
        fs::remove_file(root.join("old")).unwrap();
        fs::write(root.join("art/कला file.txt"), "updated").unwrap();
        fs::write(root.join("new"), "abc").unwrap();
        let s = scan(&root.join("art")).unwrap();
        assert_eq!(s.history[0].title, "First version");
        assert_eq!(revision_files(root, &s.history[0].id).unwrap().len(), 2);
        assert_eq!(
            s.files
                .iter()
                .map(|f| f.status.as_str())
                .collect::<Vec<_>>(),
            ["Modified", "New", "Deleted"]
        );
    }
}

#[derive(Serialize, serde::Deserialize, Debug, PartialEq, Clone)]
pub struct Branch {
    pub included: bool,
    pub name: String,
    pub tip: String,
    pub title: String,
    pub date: String,
}
pub fn branches(root: &Path) -> Result<Vec<Branch>> {
    let included = if git(root, &["rev-parse", "--verify", "HEAD"]).is_ok() {
        git(
            root,
            &[
                "for-each-ref",
                "--merged=HEAD",
                "--format=%(refname:strip=2)",
                "refs/heads/",
            ],
        )?
    } else {
        String::new()
    };
    let included: std::collections::HashSet<_> = included.lines().collect();
    let records=git(root,&[
      "for-each-ref","--sort=-committerdate",
      "--format=%(refname:strip=2)%00%(objectname)%00%(committerdate:iso8601-strict)%00%(subject)",
      "refs/heads/"])?;
    records
        .lines()
        .map(|line| {
            let mut parts = line.splitn(4, '\0');
            let name = parts.next().ok_or("Missing branch")?;
            Ok(Branch {
                included: included.contains(name),
                name: name.into(),
                tip: parts.next().ok_or("Missing tip")?.into(),
                date: parts.next().ok_or("Missing date")?.into(),
                title: parts.next().unwrap_or_default().into(),
            })
        })
        .collect()
}

#[derive(serde::Deserialize)]
pub struct BranchChange {
    pub action: String,
    pub current: String,
    pub head: String,
    pub name: String,
    pub tip: String,
}
pub fn change_branch(root: &Path, b: BranchChange) -> Result<String> {
    let verify = || -> Result<()> {
        let request = workflow::Request {
            policy: Default::default(),
            branch: b.current.clone(),
            head: b.head.clone(),
            action: String::new(),
            message: String::new(),
            paths: vec![],
        };
        let snapshot = workflow::check(root, &request)?;
        if b.head.is_empty() {
            return Err("Save a first version before creating a branch.".into());
        }
        if snapshot.files.iter().any(|f| f.status != "Unchanged") {
            return Err("Save or move your changes before working with branches.".into());
        }
        if b.name.starts_with('-')
            || b.name.starts_with('@')
            || b.name == "HEAD"
            || b.name == b.current
            || git(
                root,
                &["check-ref-format", &format!("refs/heads/{}", b.name)],
            )
            .is_err()
        {
            return Err("Choose another branch name. Try art/lighting without spaces.".into());
        }
        let refs = branches(root)?;
        let found = refs.iter().find(|r| r.name == b.name);
        if b.action == "create" {
            if refs.iter().any(|r| r.name.eq_ignore_ascii_case(&b.name)) {
                return Err("That branch already exists.".into());
            }
        } else if found.map(|r| r.tip.as_str()) != Some(b.tip.as_str()) {
            return Err("That branch changed. Open Branches again.".into());
        }
        Ok(())
    };
    verify()?;
    match b.action.as_str() {
        "create" => {
            git(
                root,
                &[
                    "switch",
                    "--no-overwrite-ignore",
                    "--no-track",
                    "-c",
                    &b.name,
                    &b.head,
                ],
            )?;
            Ok(format!("Created and switched to {}.", b.name))
        }
        "switch" => {
            git(
                root,
                &["switch", "--no-guess", "--no-overwrite-ignore", &b.name],
            )?;
            Ok(format!("Now working on {}.", b.name))
        }
        "end" => {
            git(root, &["merge-base", "--is-ancestor", &b.tip, &b.head])
                .map_err(|_| "Merge this branch into the current branch before ending it.")?;
            git(root, &["branch", "-d", "--", &b.name])?;
            Ok(format!(
                "Ended {} locally. Server branches are unchanged.",
                b.name
            ))
        }
        "merge" => {
            if git(root, &["merge-base", "--is-ancestor", &b.tip, &b.head]).is_ok() {
                return Ok("The current branch already includes these versions.".into());
            }
            let target = if git(root, &["merge-base", "--is-ancestor", &b.head, &b.tip]).is_ok() {
                b.tip.clone()
            } else {
                // Build a candidate tree without putting the working copy into a conflicted state.
                let tree=git(root,&["merge-tree","--write-tree",&b.head,&b.tip]).map_err(|_|"Automatic merge unavailable. Check for competing edits in Git. Working files are unchanged.")?;
                git(
                    root,
                    &[
                        "commit-tree",
                        tree.trim(),
                        "-p",
                        &b.head,
                        "-p",
                        &b.tip,
                        "-m",
                        &format!("Merge {} into {}", b.name, b.current),
                    ],
                )?
                .trim()
                .to_owned()
            };
            verify()?;
            git(
                root,
                &[
                    "merge",
                    "--ff-only",
                    "--no-autostash",
                    "--no-overwrite-ignore",
                    &target,
                ],
            )?;
            Ok(format!(
                "Merged {} into {} locally. Upload when ready.",
                b.name, b.current
            ))
        }
        _ => Err("Unknown branch action.".into()),
    }
}
#[test]
fn branch_cycle_preserves_work_and_checks_ancestry() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-b", "main"]).unwrap();
    for (key, val) in [
        ("user.name", "Studio"),
        ("user.email", "test@example.org"),
        ("commit.gpgsign", "false"),
    ] {
        git(root, &["config", "--local", key, val]).unwrap();
    }
    let save = |file: &str, body: &str| {
        std::fs::write(root.join(file), body).unwrap();
        git(root, &["add", "--", file]).unwrap();
        git(root, &["commit", "-m", body]).unwrap();
    };
    save("scene.txt", "base");
    let act = |action: &str, name: &str| {
        let state = scan(root).unwrap();
        let tip = branches(root)
            .unwrap()
            .into_iter()
            .find(|r| r.name == name)
            .map(|r| r.tip)
            .unwrap_or_default();
        change_branch(
            root,
            BranchChange {
                action: action.into(),
                current: state.branch,
                head: state.history[0].id.clone(),
                name: name.into(),
                tip,
            },
        )
    };
    assert!(act("create", "--force").is_err());
    act("create", "art/night").unwrap();
    save("moon.txt", "moon");
    act("switch", "main").unwrap();
    assert!(act("end", "art/night").is_err());
    std::fs::write(root.join("draft.txt"), "draft").unwrap();
    assert!(act("switch", "art/night").is_err());
    save("draft.txt", "draft");
    act("merge", "art/night").unwrap();
    assert_eq!(std::fs::read(root.join("moon.txt")).unwrap(), b"moon");
    assert!(branches(root).unwrap().iter().all(|r| r.included));
    act("end", "art/night").unwrap();
    assert_eq!(branches(root).unwrap().len(), 1);
    act("create", "conflict").unwrap();
    save("scene.txt", "night");
    act("switch", "main").unwrap();
    save("scene.txt", "day");
    assert!(act("merge", "conflict").is_err());
    let snap = scan(root).unwrap();
    assert!(snap
        .files
        .iter()
        .all(|f| f.status == "Unchanged" && f.modified.is_some() && f.size.is_some()));
    assert_eq!(std::fs::read(root.join("scene.txt")).unwrap(), b"day");
    let changed = revision_files(root, &snap.history[0].id).unwrap();
    assert_eq!(changed[0].size, Some(3));
}
#[derive(Serialize)]
pub struct FileVersion {
    #[serde(flatten)]
    version: Revision,
    path: String,
    deleted: bool,
}
pub fn file_versions(root: &Path, path: &str) -> Result<Vec<FileVersion>> {
    if path.is_empty()
        || Path::new(path)
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("Select a project file.".into());
    }
    let log = git(
        root,
        &[
            "--literal-pathspecs",
            "log",
            "-100",
            "--follow",
            "--no-show-signature",
            "--no-ext-diff",
            "--no-textconv",
            "--name-status",
            "-z",
            "--format=%H%x00%an%x00%aI%x00%s",
            "HEAD",
            "--",
            path,
        ],
    )?;
    let mut parts = log.split_terminator('\0');
    let mut versions = Vec::new();
    let bad = "Cannot read file history.";
    while let Some(id) = parts.next() {
        if id.is_empty() {
            continue;
        }
        let version = Revision {
            id: id.into(),
            author: parts.next().ok_or(bad)?.into(),
            date: parts.next().ok_or(bad)?.into(),
            title: parts.next().ok_or(bad)?.into(),
        };
        let status = parts.next().ok_or(bad)?.trim();
        if status.starts_with(['R', 'C']) {
            parts.next().ok_or(bad)?;
        }
        let name = parts.next().ok_or(bad)?;
        versions.push(FileVersion {
            version,
            path: name.into(),
            deleted: status == "D",
        });
    }
    Ok(versions)
}
pub fn version_path(root: &Path, path: &str, id: &str) -> Result<String> {
    file_versions(root, path)?
        .into_iter()
        .find(|v| v.version.id == id && !v.deleted)
        .map(|v| v.path)
        .ok_or("Choose an available file version.".into())
}
pub fn team_versions(root: &Path) -> Result<Vec<Revision>> {
    let branch = git(root, &["symbolic-ref", "--short", "HEAD"])?;
    let reference = format!("refs/remotes/origin/{}", branch.trim_end());
    let log = git(
        root,
        &[
            "log",
            "-40",
            "--no-show-signature",
            "-z",
            "--format=%H%x00%an%x00%aI%x00%s",
            &reference,
            "--",
        ],
    )
    .map_err(|_| "Check for updates on a shared branch first.")?;
    let mut fields = log.split_terminator('\0');
    let mut rows = vec![];
    while let Some(id) = fields.next() {
        rows.push(Revision {
            id: id.into(),
            author: fields.next().ok_or("Missing author")?.into(),
            date: fields.next().ok_or("Missing date")?.into(),
            title: fields.next().ok_or("Missing title")?.into(),
        });
    }
    Ok(rows)
}
// The index identifies the saved content even when unrelated assets were committed later.
pub fn review_index(root: &Path) -> Result<(String, BTreeMap<String, String>)> {
    let mut blobs = BTreeMap::new();
    let index = git(root, &["ls-files", "--stage", "-z"])?;
    for row in index.split_terminator('\0') {
        let (header, path) = row.split_once('\t').ok_or("Invalid index entry.")?;
        let mut parts = header.split_whitespace();
        if !matches!(parts.next(), Some("100644" | "100755")) {
            continue;
        }
        let id = parts.next().ok_or("Missing object id.")?;
        if parts.next() == Some("0") {
            blobs.insert(path.into(), id.into());
        }
    }
    let author = git(root, &["config", "--get", "user.name"])
        .unwrap_or_default()
        .trim()
        .chars()
        .take(100)
        .collect::<String>();
    Ok((
        if author.is_empty() {
            "Local artist".into()
        } else {
            author
        },
        blobs,
    ))
}

use serde::Serialize;
pub mod workflow;
use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct File {
    pub path: String,
    pub status: String,
    pub staged: bool,
    pub from: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Revision {
    pub id: String,
    pub author: String,
    pub date: String,
    pub title: String,
}

#[derive(Serialize, Debug)]
pub struct Snapshot {
    pub root: String,
    pub name: String,
    pub branch: String,
    pub files: Vec<File>,
    pub history: Vec<Revision>,
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    run(dir, args, None)
}

fn run(dir: &Path, args: &[&str], index: Option<&Path>) -> Result<String> {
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
    if let Some(path) = index {
        cmd.env("GIT_INDEX_FILE", path);
    }
    let out = cmd
        .current_dir(dir)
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
        ])
        .args(args)
        .output()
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
    Ok(Snapshot {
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
        files: files(&tracked, &status)?,
        history,
    })
}

pub fn revision_files(root: &Path, id: &str) -> Result<Vec<String>> {
    if !matches!(id.len(), 40 | 64) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid version".into());
    }
    Ok(git(
        root,
        &[
            "diff-tree",
            "--root",
            "--diff-merges=first-parent",
            "--no-commit-id",
            "-r",
            "--name-only",
            "-z",
            id,
            "--",
        ],
    )?
    .split_terminator('\0')
    .map(str::to_owned)
    .collect())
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

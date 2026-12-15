use super::*;
mod locks;
mod studio_tests;
use std::fs;

pub(crate) fn init(root: &Path) {
    fs::create_dir_all(root).unwrap();
    git(root, &["init", "-b", "main"]).unwrap();
    for (k, v) in [
        ("user.name", "Test"),
        ("user.email", "test@example.org"),
        ("commit.gpgsign", "false"),
    ] {
        git(root, &["config", "--local", k, v]).unwrap();
    }
}
fn request(root: &Path, action: &str, paths: &[&str]) -> Request {
    let s = scan(root).unwrap();
    Request {
        policy: Default::default(),
        action: action.into(),
        head: s.history.first().map(|v| v.id.clone()).unwrap_or_default(),
        branch: s.branch,
        paths: paths.iter().map(|s| s.to_string()).collect(),
        message: "Art update".into(),
    }
}
pub(crate) fn do_it(root: &Path, action: &str, paths: &[&str]) -> Result<String> {
    confirm(root, prepare(root, request(root, action, paths))?)
}
#[test]
fn review_and_save() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    init(root);
    let art = "कला [1].txt";
    fs::write(root.join(art), "first").unwrap();
    fs::write(root.join("other"), "excluded").unwrap();
    let review = prepare(root, request(root, "save", &[art])).unwrap();
    fs::write(root.join(art), "second").unwrap();
    assert!(confirm(root, review).is_err());
    assert!(git(root, &["ls-files"]).unwrap().is_empty());
    do_it(root, "save", &[art]).unwrap();
    assert_eq!(git(root, &["ls-files", "-z"]).unwrap(), format!("{art}\0"));
    git(root, &["add", "other"]).unwrap();
    fs::write(root.join("other"), "do not include").unwrap();
    assert!(do_it(root, "save", &["other"]).is_err());
    assert_eq!(git(root, &["show", ":other"]).unwrap(), "excluded");
    assert_eq!(
        fs::read_to_string(root.join("other")).unwrap(),
        "do not include"
    );
}
#[test]
fn local_roundtrip() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let remote = temp.path().join("remote.git");
    fs::create_dir(&remote).unwrap();
    git(&remote, &["init", "--bare", "-b", "main"]).unwrap();
    init(&a);
    git(&a, &["remote", "add", "origin", remote.to_str().unwrap()]).unwrap();
    fs::write(a.join("a"), "1").unwrap();
    do_it(&a, "save", &["a"]).unwrap();
    do_it(&a, "share", &[]).unwrap();
    git(temp.path(), &["clone", remote.to_str().unwrap(), "b"]).unwrap();
    assert_eq!(super::super::team_versions(&b).unwrap().len(), 1);
    for val in ["2", "3"] {
        fs::write(a.join("a"), val).unwrap();
        do_it(&a, "save", &["a"]).unwrap();
    }
    let review = prepare(&a, request(&a, "share", &[])).unwrap();
    assert_eq!(review.items.len(), 2);
    confirm(&a, review).unwrap();
    assert!(prepare(&b, request(&b, "share", &[]))
        .unwrap_err()
        .contains("Pull updates before uploading."));
    assert_eq!(
        git(&b, &["rev-parse", "origin/main"]).unwrap(),
        git(&remote, &["rev-parse", "main"]).unwrap()
    );
    fs::write(b.join("other"), "local").unwrap();
    assert!(do_it(&b, "update", &[]).is_err());
    fs::remove_file(b.join("other")).unwrap();
    let old = prepare(&b, request(&b, "update", &[])).unwrap();
    fs::write(a.join("a"), "4").unwrap();
    do_it(&a, "save", &["a"]).unwrap();
    do_it(&a, "share", &[]).unwrap();
    assert!(confirm(&b, old).is_err());
    assert_eq!(fs::read_to_string(b.join("a")).unwrap(), "1");
    do_it(&b, "update", &[]).unwrap();
    assert_eq!(fs::read_to_string(b.join("a")).unwrap(), "4");
    fs::write(a.join("a"), "5").unwrap();
    do_it(&a, "save", &["a"]).unwrap();
    git(&remote, &["config", "receive.denyCurrentBranch", "refuse"]).unwrap();
    git(&remote, &["config", "core.bare", "false"]).unwrap();
    assert!(do_it(&a, "share", &[]).is_err());
    assert_eq!(git(&a, &["show", "HEAD:a"]).unwrap(), "5");
    assert_eq!(git(&remote, &["show", "HEAD:a"]).unwrap(), "4");
}

#[test]
fn staged_rename_and_delete() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    init(root);
    fs::write(root.join("old name"), "first").unwrap();
    do_it(root, "save", &["old name"]).unwrap();
    git(root, &["mv", "old name", "new name"]).unwrap();
    do_it(root, "save", &["new name"]).unwrap();
    git(root, &["rm", "new name"]).unwrap();
    do_it(root, "save", &["new name"]).unwrap();
    assert!(scan(root).unwrap().files.is_empty());
}

#[test]
#[ignore = "Requires access to the public GitHub project"]
fn public_clone() {
    let temp = tempfile::tempdir().unwrap();
    let url = "https://github.com/hrishi-git/kalasetu.git";
    let s = clone_project(temp.path(), url, None).unwrap();
    assert!(s.files.iter().any(|f| f.path == "README.md"));
    assert!(clone_project(temp.path(), url, None).is_err());
}
#[test]
fn trusted_addresses() {
    for url in [
        "https://github.com/artist/art.git",
        "ssh://git@studio:2222/user/repo",
        "git@studio:artist/test.git",
    ] {
        validate_url(url).unwrap()
    }
    for url in [
        "file:///test",
        "--help",
        "https://user:pass@host/project",
        "ext::echo test",
    ] {
        assert!(validate_url(url).is_err())
    }
}
#[test]
fn setup_lfs() {
    if std::process::Command::new("git")
        .args(["lfs", "version"])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        init(root);
        do_it(root, "lfs", &[]).unwrap();
        assert!(fs::read_to_string(root.join(".gitattributes"))
            .unwrap()
            .contains("*.blend filter=lfs"));
        fs::write(root.join("scene.blend"), "art").unwrap();
        do_it(root, "save", &[".gitattributes", "scene.blend"]).unwrap();
        assert!(git(root, &["show", "HEAD:scene.blend"])
            .unwrap()
            .contains("oid sha256:"));
        let dest = root.join("restored.blend");
        let id = git(root, &["rev-parse", "HEAD"]).unwrap();
        crate::repo::assets::restore(root, id.trim(), "scene.blend", &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"art");
    }
}

#[test]
fn all_changes_across_pages() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init(root);
    fs::write(root.join(".gitignore"), "private.tmp\n").unwrap();
    fs::write(root.join("private.tmp"), "ignored").unwrap();
    fs::write(root.join("remove.txt"), "old").unwrap();
    do_it(root, "save", &[".gitignore", "remove.txt"]).unwrap();
    fs::remove_file(root.join("remove.txt")).unwrap();
    for i in 0..125 {
        fs::write(root.join(format!("art [{i}].txt")), b"art\0content").unwrap();
    }
    let snapshot = scan(root).unwrap();
    let paths: Vec<_> = snapshot
        .files
        .iter()
        .filter(|f| f.status != "Unchanged")
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(paths.len(), 126);
    do_it(root, "save", &paths).unwrap();
    let snapshot = scan(root).unwrap();
    let id = &snapshot.history[0].id;
    assert_eq!(crate::repo::revision_files(root, id).unwrap().len(), 126);
    let copy = root.join("copy.txt");
    crate::repo::assets::restore(root, id, "art [124].txt", &copy).unwrap();
    assert_eq!(fs::read(&copy).unwrap(), b"art\0content");
    fs::write(&copy, b"local").unwrap();
    assert!(crate::repo::assets::restore(root, id, "art [124].txt", &copy).is_err());
    assert_eq!(fs::read(&copy).unwrap(), b"local");
    assert!(crate::repo::assets::reserve(root, "art [1].txt", "check").is_err());
}
#[test]
fn automatic_large_files_respect_team_rules() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    init(root);
    fs::write(
        root.join(".gitattributes"),
        "*.art filter=lfs diff=lfs merge=lfs -text\n",
    )
    .unwrap();
    fs::write(root.join("hero art.art"), "binary art").unwrap();
    fs::write(root.join("notes.txt"), "regular").unwrap();
    let paths = ["hero art.art".to_string(), "notes.txt".to_string()];
    assert_eq!(
        super::super::large_file_paths(root, &paths).unwrap(),
        BTreeSet::from([paths[0].clone()])
    );
    if git(root, &["lfs", "version"]).is_ok() {
        let r = prepare(
            root,
            request(
                root,
                "save",
                &[".gitattributes", "hero art.art", "notes.txt"],
            ),
        )
        .unwrap();
        assert!(r.detail.contains("automatically"));
        assert!(r.untracked_assets.is_empty());
        confirm(root, r).unwrap();
        let head = git(root, &["rev-parse", "HEAD"]).unwrap();
        let output = tmp.path().join("thumbnail");
        assert!(super::super::assets::preview_version(
            root,
            head.trim(),
            "hero art.art",
            &output,
            true
        )
        .is_err());
        assert!(!output.exists());
        assert!(git(root, &["show", "HEAD:hero art.art"])
            .unwrap()
            .contains("oid sha256:"));
        assert_eq!(git(root, &["show", "HEAD:notes.txt"]).unwrap(), "regular");
    }
}
#[test]
fn review_flags_small_art_until_lfs_is_enabled() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    init(root);
    fs::write(root.join("portrait.PSD"), "art").unwrap();
    fs::write(root.join("notes.txt"), "notes").unwrap();
    let req = request(root, "save", &["portrait.PSD", "notes.txt"]);
    assert_eq!(
        prepare(root, req.clone()).unwrap().untracked_assets,
        ["portrait.PSD"]
    );
    assert!(!root.join(".gitattributes").exists());
    if git(root, &["lfs", "version"]).is_ok() {
        let setup = prepare(root, request(root, "lfs", &["portrait.PSD"])).unwrap();
        assert_eq!(setup.items, ["*.PSD"]);
        confirm(root, setup).unwrap();
        assert!(prepare(root, req.clone())
            .unwrap_err()
            .contains(".gitattributes"));
        let mut resumed = req;
        resumed.paths.push(".gitattributes".into());
        let review = prepare(root, resumed).unwrap();
        assert!(review.untracked_assets.is_empty());
        confirm(root, review).unwrap();
        assert!(git(root, &["show", "HEAD:portrait.PSD"])
            .unwrap()
            .contains("oid sha256:"));
    }
}
#[test]
fn timeline_recovers_renames_without_overwriting_later_edits() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    init(r);
    fs::write(r.join("old name.txt"), "first").unwrap();
    do_it(r, "save", &["old name.txt"]).unwrap();
    git(r, &["mv", "old name.txt", "new.txt"]).unwrap();
    do_it(r, "save", &["new.txt"]).unwrap();
    fs::write(r.join("new.txt"), "second").unwrap();
    do_it(r, "save", &["new.txt"]).unwrap();
    let rows = super::super::file_versions(r, "new.txt").unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2].path, "old name.txt");
    let head = &rows[0].version.id;
    let id = &rows[2].version.id;
    let token = recovery::restore_token(r, "new.txt", head).unwrap();
    fs::write(r.join("new.txt"), "draft").unwrap();
    assert!(recovery::recover(r, "new.txt", head, id, &token).is_err());
    let token = recovery::restore_token(r, "new.txt", head).unwrap();
    recovery::recover(r, "new.txt", head, id, &token).unwrap();
    assert_eq!(fs::read_to_string(r.join("new.txt")).unwrap(), "first");
    assert_eq!(recovery::list(r).unwrap().len(), 1);
    assert_eq!(git(r, &["show", ":new.txt"]).unwrap(), "second");
    git(r, &["add", "new.txt"]).unwrap();
    assert!(recovery::restore_token(r, "new.txt", head).is_err());
}
#[test]
fn policy_changes_suggestions_without_changing_tracking() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    init(root);
    fs::write(root.join("a.KRA"), "small").unwrap();
    fs::write(root.join("b.bin"), vec![0u8; 1024 * 1024]).unwrap();
    let mut req = request(root, "save", &["a.KRA", "b.bin"]);
    assert!(prepare(root, req.clone())
        .unwrap()
        .untracked_assets
        .is_empty());
    req.policy = Policy {
        extensions: vec!["kra".into()],
        mib: 1,
    };
    assert_eq!(
        prepare(root, req.clone()).unwrap().untracked_assets,
        ["a.KRA", "b.bin"]
    );
    assert!(!root.join(".gitattributes").exists());
    req.policy.extensions = vec!["../*".into()];
    assert!(prepare(root, req).is_err());
}

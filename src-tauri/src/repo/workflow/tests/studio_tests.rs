use super::*;
#[test]
fn discard_and_recover() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init(root);
    let file = root.join("a.png");
    fs::write(&file, b"saved\0").unwrap();
    do_it(root, "save", &["a.png"]).unwrap();
    fs::write(&file, b"edit\0").unwrap();
    let review = prepare(root, request(root, "discard", &["a.png"])).unwrap();
    fs::write(&file, b"changed\0").unwrap();
    assert!(confirm(root, review).is_err());
    do_it(root, "discard", &["a.png"]).unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"saved\0");
    let b = recovery::list(root).unwrap().remove(0);
    assert!(recovery::export(root, &b.id, &file).is_err());
    let output = root.join("recover.png");
    recovery::export(root, &b.id, &output).unwrap();
    assert_eq!(fs::read(output).unwrap(), b"changed\0");
    git(root, &["add", "recover.png"]).unwrap();
    assert!(do_it(root, "discard", &["recover.png"]).is_err());
}

#[test]
fn divergent_and_interrupted() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    let remote = dir.path().join("remote.git");
    fs::create_dir(&remote).unwrap();
    git(&remote, &["init", "--bare", "-b", "main"]).unwrap();
    for p in [&a, &b] {
        init(p);
        git(p, &["remote", "add", "origin", remote.to_str().unwrap()]).unwrap();
    }
    fs::write(a.join("art.png"), b"base\0").unwrap();
    do_it(&a, "save", &["art.png"]).unwrap();
    do_it(&a, "share", &[]).unwrap();
    git(&b, &["fetch", "origin"]).unwrap();
    git(&b, &["merge", "--ff-only", "origin/main"]).unwrap();
    fs::write(a.join("art.png"), b"ours\0").unwrap();
    do_it(&a, "save", &["art.png"]).unwrap();
    let local = request(&a, "share", &[]).head;
    studio::mark(&a, "main", &local).unwrap();
    assert!(studio::status(&a, true).unwrap().pending);
    fs::write(b.join("art.png"), b"theirs\0").unwrap();
    fs::write(b.join("other"), "team").unwrap();
    do_it(&b, "save", &["art.png", "other"]).unwrap();
    do_it(&b, "share", &[]).unwrap();
    let status = studio::status(&a, true).unwrap();
    assert_eq!((status.incoming, status.outgoing), (Some(1), Some(1)));
    let plan = reconcile::plan(&a, "main".into(), local.clone()).unwrap();
    assert_eq!(plan.conflicts, vec!["art.png"]);
    assert!(reconcile::combine(&a, plan.clone(), Default::default()).is_err());
    let choices = std::collections::BTreeMap::from([("art.png".into(), "team".into())]);
    fs::write(a.join("keep"), "pending").unwrap();
    assert!(reconcile::combine(&a, plan.clone(), choices.clone()).is_err());
    fs::remove_file(a.join("keep")).unwrap();
    reconcile::combine(&a, plan, choices).unwrap();
    assert_eq!(fs::read(a.join("art.png")).unwrap(), b"theirs\0");
    assert_eq!(fs::read(a.join("other")).unwrap(), b"team");
    assert_eq!(git(&a, &["rev-parse", "HEAD^1"]).unwrap().trim(), local);
    git(&a, &["push", "origin", "main"]).unwrap();
    let status = studio::status(&a, true).unwrap();
    assert!(!status.pending);
    assert_eq!(status.outgoing, Some(0));
}

#[test]
fn revert_batch_rechecks_all_paths_and_protects_staging() {
    let temp = tempfile::tempdir().unwrap();
    let r = temp.path();
    init(r);
    let paths = ["art [1].png", "art 1.png", "lost.txt", "partial.txt"];
    for path in paths {
        fs::write(r.join(path), "base").unwrap();
    }
    do_it(r, "save", &paths).unwrap();
    for path in paths {
        fs::write(r.join(path), "edited").unwrap();
    }
    fs::remove_file(r.join("lost.txt")).unwrap();
    git(r, &["add", "partial.txt"]).unwrap();
    fs::write(r.join("partial.txt"), "working").unwrap();
    fs::write(r.join("new.txt"), "new").unwrap();
    for invalid in ["new.txt", "partial.txt", "art [1].png", "../outside"] {
        assert!(do_it(r, "discard", &[paths[0], invalid]).is_err());
    }
    let group = [paths[0], paths[2]];
    let plan = prepare(r, request(r, "discard", &group)).unwrap();
    fs::write(r.join("lost.txt"), "recreated").unwrap();
    assert!(confirm(r, plan).is_err());
    assert_eq!(fs::read(r.join(paths[0])).unwrap(), b"edited");
    fs::remove_file(r.join("lost.txt")).unwrap();
    do_it(r, "discard", &group).unwrap();
    assert_eq!(fs::read(r.join(paths[0])).unwrap(), b"base");
    assert_eq!(fs::read(r.join(paths[2])).unwrap(), b"base");
    assert_eq!(fs::read(r.join(paths[1])).unwrap(), b"edited");
    assert_eq!(fs::read(r.join(paths[3])).unwrap(), b"working");
    assert_eq!(git(r, &["show", ":partial.txt"]).unwrap(), "edited");
    assert_eq!(fs::read(r.join("new.txt")).unwrap(), b"new");
    assert_eq!(recovery::list(r).unwrap().len(), 1);
}
#[test]
fn revert_across_pages() {
    let temp = tempfile::tempdir().unwrap();
    let r = temp.path();
    init(r);
    let names: Vec<_> = (0..65).map(|i| format!("frame {i}.txt")).collect();
    let paths: Vec<_> = names.iter().map(String::as_str).collect();
    for p in &paths {
        fs::write(r.join(p), "base").unwrap();
    }
    do_it(r, "save", &paths).unwrap();
    for p in &paths {
        fs::write(r.join(p), p).unwrap();
    }
    do_it(r, "discard", &paths).unwrap();
    assert!(git(r, &["status", "--porcelain"]).unwrap().is_empty());
    assert_eq!(recovery::list(r).unwrap().len(), paths.len());
}

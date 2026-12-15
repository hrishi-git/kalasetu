use super::{
    repo::{self, Result},
    worker, Project,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
use tauri::State;

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    path: String,
    blob: String,
    tags: Vec<String>,
    collections: Vec<String>,
    decision: String,
    comment: String,
}
impl Entry {
    fn valid(&self) -> bool {
        !self.path.is_empty()
            && self.path.len() <= 4096
            && self.comment.len() <= 4000
            && self.tags.len() + self.collections.len() <= 50
            && self
                .tags
                .iter()
                .chain(&self.collections)
                .all(|v| !v.trim().is_empty() && v.len() <= 80 && !v.chars().any(char::is_control))
            && matches!(
                self.decision.as_str(),
                "" | "In review" | "Approved" | "Changes requested"
            )
    }
}
#[derive(Serialize, Deserialize)]
struct Note {
    #[serde(flatten)]
    entry: Entry,
    author: String,
    time: u64,
    #[serde(skip_deserializing)]
    shared: bool,
}
#[derive(Serialize)]
pub struct Catalog {
    notes: Vec<Note>,
    blobs: BTreeMap<String, String>,
    author: String,
    skipped: usize,
}
fn folder(root: &Path, shared: bool) -> Result<PathBuf> {
    let base = if shared {
        root.join(".kalasetu")
    } else {
        repo::workflow::studio::directory(root)?
    };
    let dir = base.join("reviews");
    if base.is_symlink() || dir.is_symlink() {
        return Err("Reviews cannot use linked folders.".into());
    }
    Ok(dir)
}
fn catalog(root: &Path) -> Result<Catalog> {
    let (author, mut blobs) = repo::review_index(root)?;
    let state = repo::scan(root)?;
    for file in state
        .files
        .iter()
        .filter(|f| f.status != "Unchanged" || f.staged)
    {
        blobs.remove(&file.path);
    }
    let mut notes = vec![];
    let mut skipped = 0;
    for shared in [false, true] {
        let dir = folder(root, shared)?;
        if !dir.exists() {
            continue;
        }
        for file in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let file = file.map_err(|e| e.to_string())?;
            if file.path().extension().and_then(|v| v.to_str()) != Some("json") {
                continue;
            }
            if notes.len() + skipped >= 2000 {
                return Err("This project exceeds the 2,000 review limit.".into());
            }
            if !file.file_type().is_ok_and(|t| t.is_file())
                || !file.metadata().is_ok_and(|m| m.len() <= 16384)
            {
                skipped += 1;
                continue;
            }
            let Some(mut note) = fs::read(file.path())
                .ok()
                .and_then(|v| serde_json::from_slice::<Note>(&v).ok())
                .filter(|v| v.entry.valid() && v.author.len() <= 400)
            else {
                skipped += 1;
                continue;
            };
            note.shared = shared;
            notes.push(note);
        }
    }
    notes.sort_by_key(|n| std::cmp::Reverse(n.time));
    Ok(Catalog {
        notes,
        blobs,
        author,
        skipped,
    })
}
fn add(root: &Path, entry: Entry, shared: bool) -> Result<Catalog> {
    let current = catalog(root)?;
    if current.notes.len() + current.skipped >= 2000 {
        return Err("Review limit reached.".into());
    }
    if !entry.valid()
        || entry.path.starts_with(".kalasetu/")
        || !repo::scan(root)?
            .files
            .iter()
            .any(|f| f.path == entry.path && f.status != "Deleted")
    {
        return Err("Select a current asset. Use up to 50 short tags and collections and a shorter comment.".into());
    }
    let blob = current
        .blobs
        .get(&entry.path)
        .map(String::as_str)
        .unwrap_or_default();
    if blob != entry.blob || (blob.is_empty() && (!entry.decision.is_empty() || shared)) {
        return Err("Save the asset and reopen the library before reviewing or sharing.".into());
    }
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let note = Note {
        author: current.author,
        time: stamp.as_millis() as u64,
        entry,
        shared,
    };
    let bytes = serde_json::to_vec_pretty(&note).map_err(|e| e.to_string())?;
    if bytes.len() > 16384 {
        return Err("Please shorten the note.".into());
    }
    let dir = folder(root, shared)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("{}-{:x}.json", stamp.as_nanos(), Sha256::digest(&bytes));
    let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    use std::io::Write;
    tmp.write_all(&bytes).map_err(|e| e.to_string())?;
    tmp.persist_noclobber(dir.join(name))
        .map_err(|e| e.to_string())?;
    catalog(root)
}
#[tauri::command]
pub async fn library(
    project: State<'_, Project>,
    expected: String,
    entry: Option<Entry>,
    shared: bool,
) -> Result<Catalog> {
    let _guard = project.2.lock().await;
    let root = project.current()?;
    if root != Path::new(&expected) {
        return Err("Project changed.".into());
    }
    worker(move || match entry {
        Some(e) => add(&root, e, shared),
        None => catalog(&root),
    })
    .await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_is_versioned_and_private_notes_stay_local() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        repo::workflow::tests::init(root);
        fs::write(root.join("shot.txt"), "first").unwrap();
        repo::workflow::tests::do_it(root, "save", &["shot.txt"]).unwrap();
        let before = catalog(root).unwrap();
        let mut entry = Entry {
            path: "shot.txt".into(),
            blob: before.blobs["shot.txt"].clone(),
            tags: vec!["sky".into()],
            collections: vec!["Reel".into()],
            decision: "In review".into(),
            comment: "private".into(),
        };
        add(root, entry.clone(), false).unwrap();
        assert!(!root.join(".kalasetu").exists());
        entry.comment = "public".into();
        entry.decision = "Approved".into();
        let data = add(root, entry.clone(), true).unwrap();
        assert_eq!(data.notes.len(), 2);
        let note = data.notes.iter().find(|n| n.shared).unwrap();
        assert_eq!(note.entry.comment, "public");
        fs::write(root.join("shot.txt"), "revised").unwrap();
        assert!(add(root, entry.clone(), true).is_err());
        assert!(!catalog(root).unwrap().blobs.contains_key("shot.txt"));
        entry.path = "../escape".into();
        assert!(add(root, entry, false).is_err());
    }
}

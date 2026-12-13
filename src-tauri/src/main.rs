#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod repo;
use base64::{engine::general_purpose::STANDARD, Engine};
use repo::{
    workflow::{self, Request, Review},
    Result, Snapshot,
};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::State;

#[derive(Default)]
struct Project(
    Mutex<Option<PathBuf>>,
    Mutex<Option<Review>>,
    tauri::async_runtime::Mutex<()>,
);

impl Project {
    fn current(&self) -> Result<PathBuf> {
        self.0
            .lock()
            .unwrap()
            .clone()
            .ok_or("Open a project first.".into())
    }
}

async fn worker<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "Task interrupted. Try again.")?
}

#[tauri::command]
async fn choose(project: State<'_, Project>) -> Result<Option<Snapshot>> {
    let _lock = project.2.lock().await;
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_title("Open a trusted Git project")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let snapshot = worker(move || repo::scan(folder.path())).await?;
    project.1.lock().unwrap().take();
    *project.0.lock().unwrap() = Some(PathBuf::from(&snapshot.root));
    Ok(Some(snapshot))
}

#[tauri::command]
async fn join(project: State<'_, Project>, url: String) -> Result<Option<Snapshot>> {
    let _lock = project.2.lock().await;
    workflow::validate_url(&url)?;
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_title("Choose an empty folder for the project")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let snapshot = worker(move || workflow::clone_project(folder.path(), &url)).await?;
    project.1.lock().unwrap().take();
    *project.0.lock().unwrap() = Some(PathBuf::from(&snapshot.root));
    Ok(Some(snapshot))
}

#[tauri::command]
async fn prepare(project: State<'_, Project>, request: Request) -> Result<Review> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    project.1.lock().unwrap().take();
    let review = worker(move || workflow::prepare(&root, request)).await?;
    *project.1.lock().unwrap() = Some(review.clone());
    Ok(review)
}

#[tauri::command]
async fn confirm(project: State<'_, Project>) -> Result<String> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    let review = project
        .1
        .lock()
        .unwrap()
        .take()
        .ok_or("Review your changes first.")?;
    worker(move || workflow::confirm(&root, review)).await
}

#[tauri::command]
async fn refresh(project: State<'_, Project>) -> Result<Snapshot> {
    let _lock = project.2.lock().await;
    let root = project.current()?;
    worker(move || repo::scan(&root)).await
}

#[tauri::command]
async fn revision(project: State<'_, Project>, id: String) -> Result<Vec<String>> {
    let root = project.current()?;
    worker(move || repo::revision_files(&root, &id)).await
}

fn decode(root: &Path, path: &str, small: bool) -> Result<String> {
    let fail = "Preview unavailable";
    let root = root.canonicalize().map_err(|_| fail)?;
    let source = root.join(path).canonicalize().map_err(|_| fail)?;
    if !source.starts_with(&root)
        || !source.is_file()
        || source.metadata().map_err(|_| fail)?.len() > 64 * 1024 * 1024
    {
        return Err(fail.into());
    }
    let mut reader = image::ImageReader::open(source)
        .map_err(|_| fail)?
        .with_guessed_format()
        .map_err(|_| fail)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16000);
    limits.max_image_height = Some(16000);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let bitmap = reader.decode().map_err(|_| fail)?;
    let size = if small { 96 } else { 1200 };
    let mut bytes = Cursor::new(Vec::new());
    bitmap
        .thumbnail(size, size)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|_| fail)?;
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(bytes.into_inner())
    ))
}

#[tauri::command]
async fn preview(project: State<'_, Project>, path: String, small: bool) -> Result<String> {
    let root = project.current()?;
    worker(move || decode(&root, &path, small)).await
}

fn main() {
    tauri::Builder::default()
        .manage(Project::default())
        .invoke_handler(tauri::generate_handler![
            choose, join, prepare, confirm, refresh, revision, preview
        ])
        .run(tauri::generate_context!())
        .expect("Unable to launch KalaSetu");
}

#[test]
fn preview_stays_inside_project() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("art");
    std::fs::create_dir(&project).unwrap();
    for root in [dir.path(), project.as_path()] {
        image::RgbaImage::new(12, 12)
            .save(root.join("test.png"))
            .unwrap();
    }
    assert!(decode(&project, "test.png", true)
        .unwrap()
        .starts_with("data:image/png;base64,"));
    assert!(decode(&project, "../test.png", true).is_err());
}
